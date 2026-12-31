import { advance, type SpringState } from './spring'
import { springs, type SpringName } from './tokens'

export type MotionLevel = 'full' | 'reduced' | 'none'

const REST = {
  x: 0,
  y: 0,
  scale: 1,
  scaleX: 1,
  opacity: 1,
  clipLeft: 0,
  clipRight: 0,
  clipBottom: 0,
  /** Only for small panels: they move the layout. At rest the size is the natural one. */
  width: 0,
  height: 0,
}
export type Channel = keyof typeof REST
export type Values = Partial<Record<Channel, number>>

/** Distance to the target that nobody can see. */
const PRECISION: Record<Channel, number> = {
  x: 0.1,
  y: 0.1,
  scale: 0.0005,
  scaleX: 0.0005,
  opacity: 0.004,
  clipLeft: 0.1,
  clipRight: 0.1,
  clipBottom: 0.1,
  width: 0.1,
  height: 0.1,
}

let level: MotionLevel = 'full'
let timeScale = 1

export function setMotionLevel(next: MotionLevel): void {
  level = next
}
export const motionLevel = (): MotionLevel => level

/** Slow motion, to review animations. */
export function setTimeScale(scale: number): void {
  timeScale = scale
}

interface Track extends SpringState {
  target: number
  spring: SpringName
  moving: boolean
}

interface Job {
  channels: Set<Channel>
  resolve: (finished: boolean) => void
}

const active = new Set<Motion>()
let frame = 0
let last = 0

function tick(now: number): void {
  // A long pause, such as a hidden window, must not make everything jump.
  const dt = (Math.min(now - last, 64) / 1000) * timeScale
  last = now
  for (const motion of [...active]) motion.step(dt)
  frame = active.size > 0 ? requestAnimationFrame(tick) : 0
}

function wake(motion: Motion): void {
  active.add(motion)
  if (frame === 0) {
    last = performance.now()
    frame = requestAnimationFrame(tick)
  }
}

/**
 * Moves one element. Each property has its own spring, which always starts from what is on screen
 * and keeps its velocity, so any animation can be interrupted or reversed.
 */
export class Motion {
  private readonly tracks = new Map<Channel, Track>()
  private jobs: Job[] = []

  constructor(private readonly element: HTMLElement) {}

  get(channel: Channel): number {
    return this.tracks.get(channel)?.value ?? REST[channel]
  }

  velocity(channel: Channel): number {
    return this.tracks.get(channel)?.velocity ?? 0
  }

  /** Places the element without animating, for example while it is dragged. */
  set(values: Values): void {
    this.interrupt(Object.keys(values) as Channel[])
    for (const [channel, value] of entries(values)) {
      this.tracks.set(channel, { value, velocity: 0, target: value, spring: 'ui', moving: false })
    }
    this.render()
  }

  /**
   * Animates to `values`. Resolves to `true` at rest, or to `false` if something else took over.
   * With less motion, only the opacity is animated.
   */
  to(values: Values, spring: SpringName, velocity: Values = {}): Promise<boolean> {
    const channels = Object.keys(values) as Channel[]
    this.interrupt(channels)
    for (const [channel, target] of entries(values)) {
      const track = this.tracks.get(channel) ?? {
        value: REST[channel],
        velocity: 0,
        target,
        spring,
        moving: false,
      }
      Object.assign(track, { target, spring, moving: true })
      track.velocity = velocity[channel] ?? track.velocity
      if (level === 'none' || (level === 'reduced' && channel !== 'opacity')) settle(track)
      this.tracks.set(channel, track)
    }
    return new Promise((resolve) => {
      this.jobs.push({ channels: new Set(channels), resolve })
      this.element.style.willChange = 'transform, opacity'
      this.render()
      if (this.finishJobs()) wake(this)
    })
  }

  /** Advances the springs. Only the clock of this module calls it. */
  step(dt: number): void {
    for (const [channel, track] of this.tracks) {
      if (!track.moving) continue
      Object.assign(track, advance(track, track.target, springs[track.spring], dt))
      const precision = PRECISION[channel]
      if (
        Math.abs(track.value - track.target) < precision &&
        Math.abs(track.velocity) < precision * 20
      ) {
        settle(track)
      }
    }
    this.render()
    if (!this.finishJobs()) active.delete(this)
  }

  /** Whether something is still moving. */
  private finishJobs(): boolean {
    const still = (channel: Channel) => this.tracks.get(channel)?.moving === true
    const done = this.jobs.filter((job) => ![...job.channels].some(still))
    this.jobs = this.jobs.filter((job) => !done.includes(job))
    const moving = this.jobs.length > 0
    if (!moving) this.element.style.willChange = ''
    for (const job of done) job.resolve(true)
    return moving
  }

  private interrupt(channels: Channel[]): void {
    const cut = this.jobs.filter((job) => channels.some((channel) => job.channels.has(channel)))
    this.jobs = this.jobs.filter((job) => !cut.includes(job))
    for (const job of cut) {
      // The channels nobody replaces keep going, and need someone to wait for them.
      const rest = [...job.channels].filter((channel) => !channels.includes(channel))
      if (rest.length > 0) this.jobs.push({ channels: new Set(rest), resolve: () => undefined })
      job.resolve(false)
    }
  }

  private render(): void {
    const { style } = this.element
    const has = (channel: Channel) => this.tracks.has(channel)
    if (has('x') || has('y') || has('scale') || has('scaleX')) {
      const [x, y, scale] = [this.get('x'), this.get('y'), this.get('scale')]
      const scaleX = scale * this.get('scaleX')
      const still = x === 0 && y === 0 && scale === 1 && scaleX === 1
      // At rest there must be no transform: it would blur text and trap fixed children.
      style.transform = still ? '' : `translate(${x}px, ${y}px) scale(${scaleX}, ${scale})`
    }
    if (has('opacity')) {
      const opacity = Math.min(Math.max(this.get('opacity'), 0), 1)
      style.opacity = opacity === 1 ? '' : String(opacity)
    }
    for (const size of ['width', 'height'] as const) {
      if (has(size)) style[size] = this.tracks.get(size)?.moving ? `${this.get(size)}px` : ''
    }
    if (has('clipLeft') || has('clipRight') || has('clipBottom')) {
      const inset = 'var(--clip-inset, 0px)'
      // Past its box the shape would be cut flat: it is squeezed against the edge instead.
      const edge = (name: 'clipLeft' | 'clipRight' | 'clipBottom') => `${Math.max(0, this.get(name))}px`
      style.clipPath = `inset(${inset} ${edge('clipRight')} ${has('clipBottom') ? edge('clipBottom') : inset} ${edge('clipLeft')} round var(--clip-round, 999px))`
    }
  }
}

function settle(track: Track): void {
  track.value = track.target
  track.velocity = 0
  track.moving = false
}

function entries(values: Values): [Channel, number][] {
  return Object.entries(values) as [Channel, number][]
}

const motions = new WeakMap<HTMLElement, Motion>()

/** The only `Motion` of an element: two would fight over its style. */
export function motionOf(element: HTMLElement): Motion {
  let motion = motions.get(element)
  if (!motion) {
    motion = new Motion(element)
    motions.set(element, motion)
  }
  return motion
}
