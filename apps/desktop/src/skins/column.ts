import { STRIDE } from './model'

/** The column of basalt that the player can stand on. Its top is at zero, and one of its sides looks towards +z. */
const RADIUS = 13
const RIM = 0.45
/** What is seen of it: it fades before its end. */
const DEPTH = 7

type Point = readonly [number, number, number]
/** Areas of its picture, of 64×64: the sides, the top and the rim. */
const SIDE = [0, 0, 32, 64] as const
const TOP = [32, 0, 64, 32] as const
const GLOW = [32, 32, 64, 64] as const

/** Vertices like those of the player. All the triangles turn to the same side, so the hidden ones can be left out. */
export function columnShape(): number[] {
  const data: number[] = []
  const put = (corners: readonly Point[], normal: Point, area: readonly number[], places: readonly (readonly [number, number])[]) => {
    const [x0 = 0, y0 = 0, x1 = 0, y1 = 0] = area
    for (const i of corners.length === 3 ? [0, 1, 2] : [0, 1, 2, 0, 2, 3]) {
      const [corner, place] = [corners[i], places[i]]
      if (!corner || !place) continue
      data.push(...corner, (x0 + place[0] * (x1 - x0)) / 64, (y0 + place[1] * (y1 - y0)) / 64, ...normal)
      data.push((x0 + 0.02) / 64, (y0 + 0.02) / 64, (x1 - 0.02) / 64, (y1 - 0.02) / 64)
    }
  }
  const square = [[0, 0], [0, 1], [1, 1], [1, 0]] as const
  const up: Point = [0, 1, 0]
  for (let i = 0; i < 6; i++) {
    const [a, b, middle] = [(i * Math.PI) / 3, ((i + 1) * Math.PI) / 3, ((i + 0.5) * Math.PI) / 3]
    const at = (angle: number, radius: number, y: number): Point => [Math.cos(angle) * radius, y, Math.sin(angle) * radius]
    const spot = (angle: number) => [0.5 + Math.cos(angle) / 2, 0.5 + Math.sin(angle) / 2] as const
    const inside = RADIUS - RIM
    const out: Point = [Math.cos(middle), 0, Math.sin(middle)]
    put([at(b, RADIUS, -RIM), at(b, RADIUS, -DEPTH), at(a, RADIUS, -DEPTH), at(a, RADIUS, -RIM)], out, SIDE, square)
    put([at(b, RADIUS, 0), at(b, RADIUS, -RIM), at(a, RADIUS, -RIM), at(a, RADIUS, 0)], out, GLOW, square)
    put([[0, 0, 0], at(b, inside, 0), at(a, inside, 0)], up, TOP, [[0.5, 0.5], spot(b), spot(a)])
    put([at(b, inside, 0), at(b, RADIUS, 0), at(a, RADIUS, 0), at(a, inside, 0)], up, GLOW, square)
  }
  return data
}
export const COLUMN_VERTICES = columnShape().length / STRIDE

/** Dark stone with the marks of basalt, which go down, and an edge that is still hot. */
export function columnPicture(): HTMLCanvasElement {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = 64
  const context = canvas.getContext('2d')
  if (!context) return canvas
  const noise = (x: number, y: number) => {
    const value = Math.sin(x * 127.1 + y * 311.7) * 43758.5453
    return value - Math.floor(value)
  }
  const pixels = context.createImageData(64, 64)
  for (let y = 0; y < 64; y++) {
    for (let x = 0; x < 64; x++) {
      let color = [255, 122, 48]
      let alpha = 1
      if (x < 32) {
        const bright = 0.82 + noise(x, 0) * 0.22 + noise(x, y >> 2) * 0.14
        color = [48, 51, 60].map((part) => part * bright)
        alpha = 1 - (y / 63) ** 1.4
      } else if (y < 32) {
        // Darker under the feet.
        const away = Math.min(1, Math.hypot(x - 47.5, y - 15.5) / 9)
        const bright = (0.9 + noise(x, y) * 0.2) * (0.5 + 0.5 * away)
        color = [62, 66, 76].map((part) => part * bright)
      }
      pixels.data.set([...color, alpha * 255], (y * 64 + x) * 4)
    }
  }
  context.putImageData(pixels, 0, 0)
  return canvas
}
