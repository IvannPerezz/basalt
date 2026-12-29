import type { SkinVariant } from '../ipc/bindings'

/** Area of a texture, in pixels. */
export interface Area {
  x: number
  y: number
  width: number
  height: number
}
export type Side = 'right' | 'front' | 'left' | 'back' | 'top' | 'bottom'
type Vector = readonly [number, number, number]

/** Where the game looks for each side of a box in its texture. "Right" is the right hand of the player. */
export function sides(u: number, v: number, [w, h, d]: Vector): Record<Side, Area> {
  return {
    top: { x: u + d, y: v, width: w, height: d },
    bottom: { x: u + d + w, y: v, width: w, height: d },
    right: { x: u, y: v + d, width: d, height: h },
    front: { x: u + d, y: v + d, width: w, height: h },
    left: { x: u + d + w, y: v + d, width: d, height: h },
    back: { x: u + 2 * d + w, y: v + d, width: w, height: h },
  }
}

export type PartName = 'head' | 'body' | 'rightArm' | 'leftArm' | 'rightLeg' | 'leftLeg' | 'cape'
export interface Part {
  name: PartName
  /** Point that it turns around. The feet are at zero, and the player looks towards +z. */
  pivot: Vector
  /** Corner with the lowest coordinates, from the pivot. */
  corner: Vector
  size: Vector
  inner: readonly [number, number]
  /** Second layer, a bit larger. */
  outer?: readonly [number, number]
  grow: number
}

export function parts(variant: SkinVariant): Part[] {
  const arm: Vector = [variant === 'slim' ? 3 : 4, 12, 4]
  const leg: Vector = [4, 12, 4]
  return [
    { name: 'head', pivot: [0, 24, 0], corner: [-4, 0, -4], size: [8, 8, 8], inner: [0, 0], outer: [32, 0], grow: 0.5 },
    { name: 'body', pivot: [0, 24, 0], corner: [-4, -12, -2], size: [8, 12, 4], inner: [16, 16], outer: [16, 32], grow: 0.25 },
    { name: 'rightArm', pivot: [-5, 22, 0], corner: [1 - arm[0], -10, -2], size: arm, inner: [40, 16], outer: [40, 32], grow: 0.25 },
    { name: 'leftArm', pivot: [5, 22, 0], corner: [-1, -10, -2], size: arm, inner: [32, 48], outer: [48, 48], grow: 0.25 },
    { name: 'rightLeg', pivot: [-2, 12, 0], corner: [-2, -12, -2], size: leg, inner: [0, 16], outer: [0, 32], grow: 0.25 },
    { name: 'leftLeg', pivot: [2, 12, 0], corner: [-2, -12, -2], size: leg, inner: [16, 48], outer: [0, 48], grow: 0.25 },
  ]
}
/** Its front looks back. */
export const CAPE: Part = {
  name: 'cape',
  pivot: [0, 24, -2],
  corner: [-5, -16, 0],
  size: [10, 16, 1],
  inner: [0, 0],
  grow: 0,
}

/** Numbers of each vertex: position, place in the texture, direction of its side and limits of its area. */
export const STRIDE = 12
const EDGE = 0.02

/** Two triangles for each side of a box. */
export function box(part: Part, layer: 'inner' | 'outer', texture: readonly [number, number]): number[] {
  const [u, v] = (layer === 'outer' && part.outer) || part.inner
  const grow = layer === 'outer' ? part.grow : 0
  const areas = sides(u, v, part.size)
  const [x0, y0, z0] = part.corner.map((value) => value - grow) as [number, number, number]
  const [x1, y1, z1] = part.corner.map((value, i) => value + (part.size[i] ?? 0) + grow) as [number, number, number]
  // Corners as they are in the texture: top left, top right, bottom right and bottom left.
  const faces: Record<Side, readonly [Vector, readonly [Vector, Vector, Vector, Vector]]> = {
    front: [[0, 0, 1], [[x0, y1, z1], [x1, y1, z1], [x1, y0, z1], [x0, y0, z1]]],
    back: [[0, 0, -1], [[x1, y1, z0], [x0, y1, z0], [x0, y0, z0], [x1, y0, z0]]],
    right: [[-1, 0, 0], [[x0, y1, z0], [x0, y1, z1], [x0, y0, z1], [x0, y0, z0]]],
    left: [[1, 0, 0], [[x1, y1, z1], [x1, y1, z0], [x1, y0, z0], [x1, y0, z1]]],
    top: [[0, 1, 0], [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]]],
    bottom: [[0, -1, 0], [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]]],
  }
  // The cape turns its back.
  const turn = part.name === 'cape' ? -1 : 1
  return (Object.keys(faces) as Side[]).flatMap((side) => {
    const [normal, corners] = faces[side]
    const { x, y, width, height } = areas[side]
    const places = [
      [x, y],
      [x + width, y],
      [x + width, y + height],
      [x, y + height],
    ] as const
    // At the edges, the GPU can go a bit beyond and take the color of the next area.
    const [wide, high] = texture
    const limits = [(x + EDGE) / wide, (y + EDGE) / high, (x + width - EDGE) / wide, (y + height - EDGE) / high]
    return ([0, 1, 2, 0, 2, 3] as const).flatMap((i) => {
      const [px, py, pz] = corners[i]
      const [s, t] = places[i]
      return [px * turn, py, pz * turn, s / wide, t / high, normal[0] * turn, normal[1], normal[2] * turn, ...limits]
    })
  })
}

/** Matrices by columns, like WebGL wants them. */
export type Matrix = readonly number[]
export function multiply(a: Matrix, b: Matrix): Matrix {
  return Array.from({ length: 16 }, (_, i) => {
    const [column, row] = [i >> 2, i & 3]
    let sum = 0
    for (let k = 0; k < 4; k++) sum += (a[k * 4 + row] ?? 0) * (b[column * 4 + k] ?? 0)
    return sum
  })
}
export const move = (x: number, y: number, z: number): Matrix => [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, x, y, z, 1]
export function turnX(angle: number): Matrix {
  const [c, s] = [Math.cos(angle), Math.sin(angle)]
  return [1, 0, 0, 0, 0, c, s, 0, 0, -s, c, 0, 0, 0, 0, 1]
}
export function turnY(angle: number): Matrix {
  const [c, s] = [Math.cos(angle), Math.sin(angle)]
  return [c, 0, -s, 0, 0, 1, 0, 0, s, 0, c, 0, 0, 0, 0, 1]
}
export function turnZ(angle: number): Matrix {
  const [c, s] = [Math.cos(angle), Math.sin(angle)]
  return [c, s, 0, 0, -s, c, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
}
export function perspective(angle: number, ratio: number, near: number, far: number): Matrix {
  const f = 1 / Math.tan(angle / 2)
  const depth = 1 / (near - far)
  return [f / ratio, 0, 0, 0, 0, f, 0, 0, 0, 0, (far + near) * depth, -1, 0, 0, 2 * far * near * depth, 0]
}

/** What to draw to see the player from the front, without perspective, on 16×32 pixels. */
export function front(variant: SkinVariant): { from: Area; x: number; y: number }[] {
  const all = parts(variant)
  return (['inner', 'outer'] as const).flatMap((layer) =>
    all.flatMap((part) => {
      const place = part[layer]
      if (!place) return []
      const { front: from } = sides(...place, part.size)
      return [{ from, x: 8 + part.pivot[0] + part.corner[0], y: 32 - part.pivot[1] - part.corner[1] - part.size[1] }]
    }),
  )
}

/** Loads a picture from its `data:` address. */
export async function load(address: string): Promise<HTMLImageElement> {
  const image = new Image()
  image.src = address
  await image.decode()
  return image
}
