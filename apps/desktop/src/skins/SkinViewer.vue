<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import type { SkinVariant } from '../ipc/bindings'
import { motionLevel, resist, springs, trackVelocity, advance } from '../motion'
import { aliveAt, BIRTH_TIME, chipsAt, CRACK_TIME, fallenAt, placeAt, turnAt } from './birth'
import { fit, START } from './looks'
import { load, move, multiply, turnX, turnZ, type Matrix, type PartName } from './model'
import { createScene, type Scene } from './scene'
import SkinFront from './SkinFront.vue'
import { blend } from './stone'

/** The player in 3D. It turns with the pointer, or with the arrow keys. */
const { texture = null, variant, cape = null, stone = false, eager = false, column = false } = defineProps<{
  texture?: string | null | undefined
  variant: SkinVariant
  cape?: string | null | undefined
  label: string
  /** Made of stone. When it stops being so, the stone breaks and the skin appears. */
  stone?: boolean
  /** Leaves the stone also while the window does not have the focus. */
  eager?: boolean
  /** Stands on a column of basalt. */
  column?: boolean
}>()
const emit = defineEmits<{ waking: []; breaking: []; revealed: [] }>()

/** Radians for each pixel that the pointer moves. */
const TURN = 0.011
const TILT = 0.45

const canvas = useTemplateRef('canvas')
const flat = ref(false)

let scene: Scene | undefined
/** Kept while the stone breaks. */
let picture: HTMLImageElement | undefined
/** Seconds since it started to leave the stone. */
let age = stone ? 0 : BIRTH_TIME

const yaw = { value: START, velocity: 0 }
const pitch = { value: 0, velocity: 0 }
/** Where it stops after letting it go. */
let rest = START
let held = false
let frame = 0
let last = 0
let clock = 0

async function paintCape(address: string | null): Promise<void> {
  const image = address ? await load(address).catch(() => undefined) : undefined
  if (address !== cape) return
  scene?.paint('cape', image)
  wake()
}
function paintBirth(): void {
  const fallen = fallenAt(age)
  scene?.paint('skin', fallen < 1 ? blend(picture, fallen, Math.min(1, age / CRACK_TIME)) : picture)
}
async function paintSkin(address: string | null): Promise<void> {
  const image = address ? await load(address).catch(() => undefined) : undefined
  if (address !== texture) return
  picture = image
  paintBirth()
  wake()
}

/** How each part turns while the player breathes. */
function pose(name: PartName): Matrix {
  return age < BIRTH_TIME ? multiply(turnAt(name, age), breath(name, aliveAt(age))) : breath(name, 1)
}
function breath(name: PartName, much: number): Matrix {
  const wave = Math.sin(clock * 1.7) * much
  // The arms swing like those of a player that does nothing in the game.
  const open = 0.05 + Math.cos(clock * 1.8) * 0.05 * much
  const swing = Math.sin(clock * 1.34) * 0.05 * much
  if (name === 'rightArm') return multiply(turnZ(-open), turnX(swing))
  if (name === 'leftArm') return multiply(turnZ(open), turnX(-swing))
  if (name === 'head') return turnX(wave * 0.015)
  if (name === 'cape') return turnX(0.13 + wave * 0.03)
  return move(0, 0, 0)
}

function draw(): void {
  const element = canvas.value
  if (element) scene?.draw(element.width, element.height, {
    yaw: yaw.value,
    pitch: pitch.value,
    pose,
    column,
    place: age < BIRTH_TIME ? placeAt(age) : undefined,
    chips: age > 0 && age < BIRTH_TIME ? chipsAt(age) : undefined,
  })
}

function step(now: number): void {
  const dt = Math.min(now - last, 64) / 1000
  last = now
  if (!held) {
    Object.assign(yaw, advance(yaw, rest, { damping: 1, response: 0.7 }, dt))
    Object.assign(pitch, advance(pitch, 0, springs.gesture, dt))
  }
  const breathing = motionLevel() === 'full' && document.hasFocus()
  if (breathing) clock += dt
  // It waits until somebody looks: the window comes back from the browser.
  const leaving = !stone && age < BIRTH_TIME && picture !== undefined
  if (leaving && (breathing || eager || motionLevel() !== 'full')) {
    const before = age
    age = motionLevel() === 'full' ? Math.min(BIRTH_TIME, age + dt) : BIRTH_TIME
    if (fallenAt(before) < 1) paintBirth()
    if (motionLevel() === 'full') {
      if (before === 0) emit('waking')
      if (before < CRACK_TIME && age >= CRACK_TIME) emit('breaking')
    }
    if (age === BIRTH_TIME) emit('revealed')
  }
  draw()
  const still = Math.abs(yaw.value - rest) < 0.001 && Math.abs(pitch.value) < 0.001 && Math.abs(yaw.velocity) < 0.01
  // Nothing moves while nobody looks.
  frame = held || breathing || !still || (leaving && eager) ? requestAnimationFrame(step) : 0
}
function wake(): void {
  if (frame || !scene) return
  last = performance.now()
  frame = requestAnimationFrame(step)
}

const speed = trackVelocity()
let from = { x: 0, y: 0, yaw: 0, pitch: 0 }
function grab(event: PointerEvent): void {
  if (event.button !== 0) return
  canvas.value?.setPointerCapture(event.pointerId)
  // It is taken from where it is, also while it still turns.
  from = { x: event.clientX, y: event.clientY, yaw: yaw.value, pitch: pitch.value }
  held = true
  speed.add(event)
  wake()
}
function drag(event: PointerEvent): void {
  if (!held) return
  speed.add(event)
  yaw.value = from.yaw + (event.clientX - from.x) * TURN
  pitch.value = resist(from.pitch + (event.clientY - from.y) * TURN, -TILT, TILT)
}
function release(event: PointerEvent): void {
  if (!held) return
  held = false
  const { x, y } = speed.read(event.timeStamp)
  yaw.velocity = x * TURN
  pitch.velocity = y * TURN
  // A spring that is let go without a target stops here.
  rest = yaw.value + (motionLevel() === 'full' ? yaw.velocity * 0.223 : 0)
  if (motionLevel() !== 'full') yaw.velocity = pitch.velocity = 0
  wake()
}
function key(event: KeyboardEvent): void {
  const by = { ArrowLeft: -Math.PI / 4, ArrowRight: Math.PI / 4 }[event.key]
  if (by === undefined) return
  event.preventDefault()
  rest += by
  wake()
}

const sizes = new ResizeObserver(() => {
  const element = canvas.value
  if (!element) return
  // At once: changing the size erases it.
  if (fit(element)) draw()
  wake()
})
function start(): void {
  scene = canvas.value ? createScene(canvas.value) : undefined
  if (!scene) {
    flat.value = true
    // There is no stone to break.
    if (!stone && age < BIRTH_TIME) emit('revealed')
    return
  }
  scene.shape(variant)
  void paintSkin(texture)
  void paintCape(cape)
}
/** The system can take the GPU away, for example after sleeping. */
function lost(event: Event): void {
  event.preventDefault()
  cancelAnimationFrame(frame)
  frame = 0
  scene = undefined
}
onMounted(() => {
  start()
  if (canvas.value) sizes.observe(canvas.value)
  addEventListener('focus', wake)
})
watch(
  () => texture,
  (address) => {
    // Another skin is seen from the front, by the shortest way.
    if (!held) rest = START + Math.round((yaw.value - START) / (2 * Math.PI)) * 2 * Math.PI
    void paintSkin(address)
  },
)
watch(
  () => cape,
  (address) => void paintCape(address),
)
watch(
  () => variant,
  () => {
    scene?.shape(variant)
    wake()
  },
)
watch(
  () => stone,
  (on) => {
    if (on) {
      age = 0
      picture = undefined
      paintBirth()
    } else if (flat.value) emit('revealed')
    wake()
  },
)
onBeforeUnmount(() => {
  removeEventListener('focus', wake)
  sizes.disconnect()
  cancelAnimationFrame(frame)
  scene?.free()
  scene = undefined
})
</script>

<template>
  <SkinFront v-if="flat && texture" :texture :variant class="mx-auto h-full" role="img" :aria-label="label" />
  <canvas
    v-else
    ref="canvas"
    class="viewer"
    tabindex="0"
    role="img"
    :aria-label="label"
    @pointerdown="grab"
    @pointermove="drag"
    @pointerup="release"
    @pointercancel="release"
    @keydown="key"
    @webglcontextlost="lost"
    @webglcontextrestored="start"
  />
</template>

<style scoped>
.viewer {
  display: block;
  width: 100%;
  height: 100%;
  border-radius: var(--r-card);
  cursor: grab;
  touch-action: none;
}
.viewer:active {
  cursor: grabbing;
}
</style>
