import type { Box, Layer, Symbol } from './symbols'

type Point = readonly [x: number, y: number]
/** Where one pixel goes in each direction of the game: to the right, away and down. */
interface View {
  right: Point
  away: Point
  down: Point
}
/** In degrees: how much it is turned, and from how high it is seen. */
function look(turn: number, height: number): View {
  const [a, b] = [(turn * Math.PI) / 180, (height * Math.PI) / 180]
  return {
    right: [Math.cos(a), Math.sin(a) * Math.sin(b)],
    away: [Math.sin(a), -Math.cos(a) * Math.sin(b)],
    down: [0, Math.cos(b)],
  }
}
/** Blocks are isometric. Creatures are seen almost from the front, so their face is what matters. */
export const views: Record<'blocks' | 'mobs', View> = { blocks: look(45, 35.264), mobs: look(28, 12) }
/** Each face gets less light than the one before, like in the inventory of the game. */
const LIGHT = { top: 1, front: 0.84, side: 0.62 }

/** Side of the icons that are saved. */
export const SMALL = 128

export type Textures = ReadonlyMap<string, CanvasImageSource & { width: number; height: number }>
/** From the three directions of the game to the two of the picture. */
const project = ({ right, away, down }: View, x: number, y: number, z: number): Point => [
  right[0] * x + away[0] * z + down[0] * y,
  right[1] * x + away[1] * z + down[1] * y,
]

/** The square that some boxes take, before changing its size. */
export function bounds(boxes: readonly Pick<Box, 'at' | 'size'>[], view: View): { left: number; top: number; width: number; height: number } {
  const points = boxes.flatMap(({ at: [x, y, z], size: [w, h, d] }) =>
    [0, 1, 2, 3, 4, 5, 6, 7].map((i) => project(view, x + (i & 1 ? w : 0), y + (i & 2 ? h : 0), z + (i & 4 ? d : 0))),
  )
  const [xs, ys] = [points.map(([x]) => x), points.map(([, y]) => y)]
  const [left, top] = [Math.min(...xs), Math.min(...ys)]
  return { left, top, width: Math.max(...xs) - left, height: Math.max(...ys) - top }
}

/** The part of an item that is not empty. */
function solid(picture: HTMLCanvasElement): readonly [x: number, y: number, width: number, height: number] {
  const { width, height } = picture
  const pixels = picture.getContext('2d')?.getImageData(0, 0, width, height).data ?? []
  let [left, top, right, bottom] = [width, height, 0, 0]
  for (let i = 3; i < pixels.length; i += 4) {
    if (!pixels[i]) continue
    const [x, y] = [((i - 3) / 4) % width, Math.floor((i - 3) / 4 / width)]
    left = Math.min(left, x)
    top = Math.min(top, y)
    right = Math.max(right, x + 1)
    bottom = Math.max(bottom, y + 1)
  }
  return [left, top, Math.max(1, right - left), Math.max(1, bottom - top)]
}

/** Every pixel ends up with the same size in the small picture, so it does not become blurry. */
function drawFlat(context: CanvasRenderingContext2D, picture: HTMLCanvasElement | null, side: number, part: number): void {
  if (!picture?.width) return
  const [x, y, width, height] = solid(picture)
  const step = side / SMALL
  const even = (value: number): number => Math.round(value / step) * step
  const pixel = Math.max(step, even((side * part) / Math.max(width, height)))
  const [w, h] = [width * pixel, height * pixel]
  context.drawImage(picture, x, y, width, height, even((side - w) / 2), even((side - h) / 2), w, h)
}

/** One face by itself, with its color and its light. */
function face(textures: Textures, layers: readonly Layer[], light: number): HTMLCanvasElement | null {
  const canvas = document.createElement('canvas')
  canvas.width = 0
  const context = canvas.getContext('2d')
  if (!context) return null
  for (const { texture, part, tint, across, turned } of layers) {
    const picture = textures.get(texture)
    if (!picture) continue
    // The frames of an animated texture are one below the other.
    const detail = across ? picture.width / across : 1
    const [x, y, w, h] = part ? [part[0] * detail, part[1] * detail, part[2] * detail, part[3] * detail] : [0, 0, picture.width, picture.width]
    if (!w || !h) continue
    const layer = document.createElement('canvas')
    ;[layer.width, layer.height] = [w, h]
    const paint = layer.getContext('2d')
    if (!paint) return null
    if (turned) paint.setTransform(-1, 0, 0, -1, w, h)
    paint.drawImage(picture, x, y, w, h, 0, 0, w, h)
    for (const color of [tint, `rgb(${[light, light, light].map((l) => Math.round(l * 255)).join(' ')})`]) {
      if (!color) continue
      paint.globalCompositeOperation = 'multiply'
      paint.fillStyle = color
      paint.fillRect(0, 0, w, h)
      paint.globalCompositeOperation = 'destination-in'
      paint.drawImage(picture, x, y, w, h, 0, 0, w, h)
      paint.globalCompositeOperation = 'source-over'
    }
    if (!canvas.width || canvas.width !== w || canvas.height !== h) [canvas.width, canvas.height] = [w, h]
    context.drawImage(layer, 0, 0)
  }
  return canvas
}

/** Draws it in the middle of a square. It has to be much larger than what will be seen, so its edges end up smooth. */
export function drawSymbol(context: CanvasRenderingContext2D, symbol: Symbol, textures: Textures, side: number, part: number): void {
  context.save()
  context.imageSmoothingEnabled = false
  if (symbol.flat) {
    drawFlat(context, face(textures, [{ texture: symbol.flat }], 1), side, part)
    context.restore()
    return
  }
  const view = views[symbol.group === 'mobs' ? 'mobs' : 'blocks']
  const { left, top, width, height } = bounds(symbol.boxes, view)
  const scale = (side * part) / Math.max(width, height)
  const [startX, startY] = [(side - width * scale) / 2 - left * scale, (side - height * scale) / 2 - top * scale]
  const place = (picture: HTMLCanvasElement | null, [x, y]: Point, u: Point, v: Point, w: number, h: number): void => {
    if (!picture?.width) return
    context.setTransform(u[0] * scale, u[1] * scale, v[0] * scale, v[1] * scale, startX + x * scale, startY + y * scale)
    // A little larger, so nothing is seen between two faces.
    context.drawImage(picture, -0.02, -0.02, w + 0.04, h + 0.04)
  }
  const { right, away, down } = view
  const toFront: Point = [-away[0], -away[1]]

  for (const { at: [x, y, z], size: [w, h, d], ...faces } of symbol.boxes) {
    place(face(textures, faces.top, LIGHT.top), project(view, x, y, z + d), right, toFront, w, d)
    place(face(textures, faces.side, LIGHT.side), project(view, x + w, y, z), away, down, d, h)
    place(face(textures, faces.front, LIGHT.front), project(view, x, y, z), right, down, w, h)
  }
  context.restore()
}
