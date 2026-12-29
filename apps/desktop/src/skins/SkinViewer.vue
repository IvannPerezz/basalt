<script setup lang="ts">
import { onBeforeUnmount, onMounted, ref, useTemplateRef, watch } from 'vue'

import type { SkinVariant } from '../ipc/bindings'
import { motionLevel, resist, springs, trackVelocity, advance } from '../motion'
import {
  box,
  CAPE,
  load,
  move,
  multiply,
  parts,
  perspective,
  STRIDE,
  turnX,
  turnY,
  turnZ,
  type Matrix,
  type PartName,
} from './model'
import SkinFront from './SkinFront.vue'

/** The player in 3D. It turns with the pointer, or with the arrow keys. */
const { texture, variant, cape = null } = defineProps<{
  texture: string
  variant: SkinVariant
  cape?: string | null | undefined
  label: string
}>()

const VERTEX = `
attribute vec3 position; attribute vec2 place; attribute vec3 normal; attribute vec4 limits;
uniform mat4 camera; uniform mat4 model;
varying vec2 spot; varying float light; varying vec4 area;
void main() {
  area = limits;
  vec4 at = model * vec4(position, 1.0);
  vec3 side = mat3(model) * normal;
  light = 0.66 + 0.34 * max(dot(side, normalize(vec3(-0.35, 0.7, 0.8))), 0.0);
  spot = place;
  gl_Position = camera * at;
}`
const FRAGMENT = `
precision mediump float;
uniform sampler2D skin; varying vec2 spot; varying float light; varying vec4 area;
void main() {
  vec4 color = texture2D(skin, clamp(spot, area.xy, area.zw));
  if (color.a < 0.02) discard;
  gl_FragColor = vec4(color.rgb * light * color.a, color.a);
}`
/** Radians for each pixel that the pointer moves. */
const TURN = 0.011
const TILT = 0.45
const START = -0.45

const canvas = useTemplateRef('canvas')
const flat = ref(false)

interface Shape {
  name: PartName
  pivot: readonly [number, number, number]
  first: number
  layer: 'inner' | 'outer'
}
interface Scene {
  gl: WebGLRenderingContext
  camera: WebGLUniformLocation | null
  model: WebGLUniformLocation | null
  skin: WebGLTexture
  cape: WebGLTexture
}
let scene: Scene | undefined
let shapes: Shape[] = []
let ready = false
let wearsCape = false

const yaw = { value: START, velocity: 0 }
const pitch = { value: 0, velocity: 0 }
/** Where it stops after letting it go. */
let rest = START
let held = false
let frame = 0
let last = 0
let clock = 0

function build(gl: WebGLRenderingContext): Scene | undefined {
  const program = gl.createProgram()
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, FRAGMENT],
  ] as const) {
    const shader = gl.createShader(type)
    if (!shader) return undefined
    gl.shaderSource(shader, source)
    gl.compileShader(shader)
    gl.attachShader(program, shader)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    console.warn(gl.getProgramInfoLog(program))
    return undefined
  }
  gl.useProgram(program)
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  let offset = 0
  for (const [name, size] of [['position', 3], ['place', 2], ['normal', 3], ['limits', 4]] as const) {
    const at = gl.getAttribLocation(program, name)
    gl.enableVertexAttribArray(at)
    gl.vertexAttribPointer(at, size, gl.FLOAT, false, STRIDE * 4, offset * 4)
    offset += size
  }
  gl.enable(gl.DEPTH_TEST)
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA)
  const picture = () => {
    const made = gl.createTexture()
    gl.bindTexture(gl.TEXTURE_2D, made)
    for (const name of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) {
      gl.texParameteri(gl.TEXTURE_2D, name, gl.NEAREST)
    }
    for (const name of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, name, gl.CLAMP_TO_EDGE)
    return made
  }
  return {
    gl,
    camera: gl.getUniformLocation(program, 'camera'),
    model: gl.getUniformLocation(program, 'model'),
    skin: picture(),
    cape: picture(),
  }
}

function shape(): void {
  if (!scene) return
  const data: number[] = []
  shapes = []
  const all = parts(variant)
  // What can be transparent goes last.
  for (const layer of ['inner', 'outer'] as const) {
    for (const part of layer === 'inner' ? [...all, CAPE] : all) {
      shapes.push({ name: part.name, pivot: part.pivot, first: data.length / STRIDE, layer })
      data.push(...box(part, layer, part === CAPE ? [64, 32] : [64, 64]))
    }
  }
  scene.gl.bufferData(scene.gl.ARRAY_BUFFER, new Float32Array(data), scene.gl.STATIC_DRAW)
}

async function paint(target: 'skin' | 'cape', address: string | null): Promise<void> {
  const wanted = () => address === (target === 'skin' ? texture : cape)
  const image = address ? await load(address).catch(() => undefined) : undefined
  if (!scene || !wanted()) return
  if (target === 'cape') wearsCape = image !== undefined
  else ready = image !== undefined
  if (image) {
    const { gl } = scene
    gl.bindTexture(gl.TEXTURE_2D, scene[target])
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
  }
  wake()
}

/** How each part turns while the player breathes. */
function pose(name: PartName): Matrix {
  const wave = Math.sin(clock * 1.7)
  if (name === 'rightArm') return multiply(turnZ(-0.05 - wave * 0.02), turnX(Math.sin(clock * 1.3) * 0.05))
  if (name === 'leftArm') return multiply(turnZ(0.05 + wave * 0.02), turnX(-Math.sin(clock * 1.3) * 0.05))
  if (name === 'head') return turnX(wave * 0.015)
  if (name === 'cape') return turnX(0.13 + wave * 0.03)
  return move(0, 0, 0)
}

function draw(): void {
  const element = canvas.value
  if (!scene || !element) return
  const { gl } = scene
  const [width, height] = [element.width, element.height]
  gl.viewport(0, 0, width, height)
  gl.clearColor(0, 0, 0, 0)
  gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT)
  if (!ready || !width || !height) return
  const ratio = width / height
  // Far enough for the player to fit also in a narrow place.
  const far = 58 * Math.max(1, 0.62 / ratio)
  const view = multiply(move(0, 0, -far), turnX(pitch.value + 0.08))
  gl.uniformMatrix4fv(scene.camera, false, multiply(perspective(0.68, ratio, 1, 400), view))
  const player = multiply(turnY(yaw.value), move(0, -16, 0))
  for (const { name, pivot, first } of shapes) {
    if (name === 'cape' && !wearsCape) continue
    gl.bindTexture(gl.TEXTURE_2D, name === 'cape' ? scene.cape : scene.skin)
    gl.uniformMatrix4fv(scene.model, false, multiply(multiply(player, move(...pivot)), pose(name)))
    gl.drawArrays(gl.TRIANGLES, first, 36)
  }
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
  draw()
  const still = Math.abs(yaw.value - rest) < 0.001 && Math.abs(pitch.value) < 0.001 && Math.abs(yaw.velocity) < 0.01
  // Nothing moves while nobody looks.
  frame = held || breathing || !still ? requestAnimationFrame(step) : 0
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
  const scale = Math.min(devicePixelRatio, 2)
  element.width = Math.round(element.clientWidth * scale)
  element.height = Math.round(element.clientHeight * scale)
  // At once: changing the size erases it.
  draw()
  wake()
})
function start(): void {
  const gl = canvas.value?.getContext('webgl', { alpha: true, antialias: true })
  scene = gl ? build(gl) : undefined
  if (!scene) {
    flat.value = true
    return
  }
  shape()
  void paint('skin', texture)
  void paint('cape', cape)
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
  (address) => void paint('skin', address),
)
watch(
  () => cape,
  (address) => void paint('cape', address),
)
watch(
  () => variant,
  () => {
    shape()
    wake()
  },
)
onBeforeUnmount(() => {
  removeEventListener('focus', wake)
  sizes.disconnect()
  cancelAnimationFrame(frame)
  scene?.gl.getExtension('WEBGL_lose_context')?.loseContext()
  scene = undefined
})
</script>

<template>
  <SkinFront v-if="flat" :texture :variant class="mx-auto h-full" role="img" :aria-label="label" />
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
