import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

import { Motion, setMotionLevel } from './motion'
import { advance, physical, project, resist } from './spring'
import { springs } from './tokens'

const element = () => ({ style: {} as CSSStyleDeclaration }) as HTMLElement

describe('springs', () => {
  it.each([
    ['ui', 439, 41.9],
    ['press', 632, 35.2],
    ['pop', 322, 26.9],
    ['bouncy', 224, 18.6],
    ['gesture', 322, 28.7],
    ['exit', 816, 57.1],
  ] as const)('%s matches the specification', (name, stiffness, damping) => {
    const real = physical(springs[name])
    expect(Math.abs(real.stiffness - stiffness)).toBeLessThan(1)
    expect(Math.abs(real.damping - damping)).toBeLessThan(0.1)
  })

  it('gives the same result at any frame rate', () => {
    for (const config of [springs.ui, springs.bouncy]) {
      let slow = { value: 0, velocity: 300 }
      let fast = slow
      for (let i = 0; i < 6; i++) slow = advance(slow, 100, config, 1 / 30)
      for (let i = 0; i < 48; i++) fast = advance(fast, 100, config, 1 / 240)
      expect(fast.value).toBeCloseTo(slow.value, 6)
      expect(fast.velocity).toBeCloseTo(slow.velocity, 5)
    }
  })

  it('bounces only when it should', () => {
    const peak = (config: { damping: number; response: number }) => {
      let state = { value: 0, velocity: 0 }
      let max = 0
      for (let i = 0; i < 240; i++) {
        state = advance(state, 1, config, 1 / 120)
        max = Math.max(max, state.value)
      }
      expect(state.value).toBeCloseTo(1, 3)
      return max
    }
    expect(peak(springs.ui)).toBeLessThanOrEqual(1)
    expect(peak(springs.exit)).toBeLessThanOrEqual(1)
    expect(peak(springs.bouncy)).toBeGreaterThan(1.05)
  })

  it('projects a throw and resists past the limits', () => {
    expect(project(1000)).toBeCloseTo(499)
    expect(resist(50, 0, 100)).toBe(50)
    expect(resist(200, 0, 100)).toBeGreaterThan(100)
    expect(resist(200, 0, 100)).toBeLessThan(155)
  })
})

describe('Motion', () => {
  let time = 0
  let next: FrameRequestCallback | undefined
  const run = (frames: number) => {
    for (let i = 0; i < frames && next; i++) {
      const callback = next
      next = undefined
      time += 1000 / 60
      callback(time)
    }
  }

  beforeEach(() => {
    setMotionLevel('full')
    vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {
      next = callback
      return 1
    })
    vi.spyOn(performance, 'now').mockImplementation(() => time)
  })
  afterEach(() => {
    run(1000)
    vi.unstubAllGlobals()
    vi.restoreAllMocks()
  })

  it('turns around from the visible value and keeps the velocity', async () => {
    const motion = new Motion(element())
    const first = motion.to({ x: 100 }, 'ui')
    run(5)
    const [value, velocity] = [motion.get('x'), motion.velocity('x')]
    expect(value).toBeGreaterThan(0)
    expect(value).toBeLessThan(100)

    const second = motion.to({ x: 0 }, 'ui')
    expect(motion.get('x')).toBe(value)
    expect(motion.velocity('x')).toBe(velocity)
    expect(await first).toBe(false)
    run(1)
    expect(motion.get('x')).toBeGreaterThan(value)
    run(500)
    expect(await second).toBe(true)
    expect(motion.get('x')).toBe(0)
  })

  it('leaves nothing behind at rest', async () => {
    const target = element()
    const motion = new Motion(target)
    motion.set({ scale: 0.92, opacity: 0 })
    const done = motion.to({ scale: 1, opacity: 1 }, 'pop')
    expect(target.style.willChange).not.toBe('')
    run(500)
    expect(await done).toBe(true)
    expect(target.style).toMatchObject({ transform: '', opacity: '', willChange: '' })
    expect(next).toBeUndefined()
  })

  it('finishes the properties that a second animation does not touch', () => {
    const motion = new Motion(element())
    void motion.to({ x: 10, opacity: 0 }, 'ui')
    run(2)
    void motion.to({ x: 0 }, 'ui')
    run(500)
    expect(motion.get('opacity')).toBe(0)
  })

  it('only fades with reduced motion, and jumps with none', async () => {
    setMotionLevel('reduced')
    const motion = new Motion(element())
    void motion.to({ x: 100, opacity: 0 }, 'pop')
    expect(motion.get('x')).toBe(100)
    expect(motion.get('opacity')).toBe(1)

    setMotionLevel('none')
    expect(await motion.to({ opacity: 0 }, 'exit')).toBe(true)
    expect(motion.get('opacity')).toBe(0)
  })
})
