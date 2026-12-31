import { parts, sides } from './model'

const SIZE = 64
type Color = readonly [number, number, number]
const LAVA: readonly Color[] = [[255, 125, 51], [255, 160, 90]]

/** Always the same numbers, so the stone is always the same. */
export function numbers(seed: number): () => number {
  let state = seed
  return () => (state = (state * 16807) % 2147483647) / 2147483647
}

/** How high each pixel of a skin is on the player, from 0 at the feet to 1. Below zero, it is not used. */
export function heights(): Float32Array {
  const out = new Float32Array(SIZE * SIZE).fill(-1)
  for (const part of parts('classic')) {
    for (const [u, v] of [part.inner, ...(part.outer ? [part.outer] : [])]) {
      const top = part.pivot[1] + part.corner[1] + part.size[1]
      for (const [side, area] of Object.entries(sides(u, v, part.size))) {
        for (let y = 0; y < area.height; y++) {
          const height = side === 'top' ? top : side === 'bottom' ? top - part.size[1] : top - y - 0.5
          out.fill(height / 32, (area.y + y) * SIZE + area.x, (area.y + y) * SIZE + area.x + area.width)
        }
      }
    }
  }
  return out
}

interface Stone {
  canvas: HTMLCanvasElement
  context: CanvasRenderingContext2D
  /** The pixels of the stone. */
  data: Uint8ClampedArray
  /** When each pixel falls, from 0 to 1. */
  when: Float32Array
  /** When lava comes out of each pixel, from 0 to 1. Those of 2 never have it. */
  open: Float32Array
}
let stone: Stone | undefined

function carve(): Stone | undefined {
  const canvas = Object.assign(document.createElement('canvas'), { width: SIZE, height: SIZE })
  const context = canvas.getContext('2d', { willReadFrequently: true })
  if (!context) return undefined
  const next = numbers(7)
  const open = new Float32Array(SIZE * SIZE).fill(2)
  // The first ones are always there.
  for (let i = 0; i < 120; i++) {
    let [x, y] = [Math.floor(next() * SIZE), Math.floor(next() * SIZE)]
    for (let step = 0; step < 7; step++) {
      if (x >= 0 && x < SIZE && y < SIZE) {
        const at = y * SIZE + x
        open[at] = Math.min(open[at] ?? 2, i < 26 ? 0 : (i - 26) / 100 + step * 0.01)
      }
      if (next() < 0.5) x += next() < 0.5 ? 1 : -1
      else y++
    }
  }
  const data = new Uint8ClampedArray(SIZE * SIZE * 4)
  const when = heights()
  // The second layer has no stone: it would hide the first one.
  const covered = new Set<number>()
  for (const part of parts('classic')) {
    for (const area of Object.values(sides(...part.inner, part.size))) {
      for (let y = area.y; y < area.y + area.height; y++) for (let x = area.x; x < area.x + area.width; x++) covered.add(y * SIZE + x)
    }
  }
  for (let i = 0; i < SIZE * SIZE; i++) {
    const grey = 52 + Math.floor(next() * 22)
    data.set([grey, grey + 3, grey + 10, covered.has(i) ? 255 : 0], i * 4)
  }
  // It falls in pieces of 2×2.
  const pieces = Array.from({ length: (SIZE * SIZE) / 4 }, () => next() * 0.12)
  for (let i = 0; i < SIZE * SIZE; i++) {
    const piece = (i >> 7) * (SIZE / 2) + ((i % SIZE) >> 1)
    when[i] = Math.min(0.94, Math.max(0, (1 - (when[i] ?? 0)) * 0.86 + (pieces[piece] ?? 0)))
  }
  return { canvas, context, data, when, open }
}

/** The skin where the stone has already fallen, with lava at the edge and in the cracks that are open. */
export function blend(skin: HTMLImageElement | undefined, fallen: number, cracked = 0): HTMLCanvasElement | undefined {
  stone ??= carve()
  if (!stone) return undefined
  const { canvas, context, data, when, open } = stone
  context.clearRect(0, 0, SIZE, SIZE)
  if (skin) context.drawImage(skin, 0, 0, SIZE, SIZE)
  const image = context.getImageData(0, 0, SIZE, SIZE)
  for (let i = 0; i < when.length; i++) {
    const left = (when[i] ?? 0) - fallen
    if (skin && left <= 0) {
      // It is still hot for a moment.
      const heat = Math.max(0, 1 + left / 0.06)
      if (heat && (image.data[i * 4 + 3] ?? 0) > 0) {
        LAVA[1]?.forEach((value, k) => {
          const now = image.data[i * 4 + k] ?? 0
          image.data[i * 4 + k] = now + (value - now) * heat
        })
      }
    } else {
      image.data.set(data.subarray(i * 4, i * 4 + 4), i * 4)
      const hot = cracked - (open[i] ?? 2)
      if (hot >= 0) image.data.set(LAVA[(i * 7) % 3 ? 1 : 0] ?? [], i * 4)
      // The stone around gets red before it falls.
      else if (cracked > 0) image.data[i * 4] = (data[i * 4] ?? 0) + 46 * cracked
    }
  }
  context.putImageData(image, 0, 0)
  return canvas
}

/** Colors of the pieces: stone above and lava below, for cubes of one pixel. */
export function chipColors(): HTMLCanvasElement {
  const canvas = Object.assign(document.createElement('canvas'), { width: 4, height: 4 })
  const context = canvas.getContext('2d')
  if (context) {
    context.fillStyle = '#4a4e59'
    context.fillRect(0, 0, 4, 2)
    context.fillStyle = '#ff9a4d'
    context.fillRect(0, 2, 4, 2)
  }
  return canvas
}
