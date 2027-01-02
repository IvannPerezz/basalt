import { drawSymbol, SMALL, type Textures } from './isometric'
import type { Symbol } from './symbols'

/** How an icon was made, so it can be changed later. */
export interface Recipe {
  /** One color, or the two of a gradient. */
  colors: [string] | [string, string]
  /** Direction of the gradient, in degrees. */
  angle: number
  letters: string
  /** Color of the letters. */
  ink: string
  /** Drawing of the game. With one, the letters are not seen. */
  symbol: string | null
}

/** It is drawn larger first, so its edges are smooth. */
const LARGE = SMALL * 4
export const MAX_LETTERS = 3

const COLOR = /^#[0-9a-f]{6}$/i

/** The letters as they are seen: an emoji counts as one. */
export const split = (text: string): string[] =>
  [...new Intl.Segmenter(undefined, { granularity: 'grapheme' }).segment(text)].map(({ segment }) => segment)

const hueOf = (name: string): number => [...name].reduce((sum, c) => (sum * 31 + c.charCodeAt(0)) % 360, 7)

function channels(hue: number, saturation: number, lightness: number): number[] {
  const reach = saturation * Math.min(lightness, 1 - lightness)
  return [0, 8, 4].map((n) => {
    const k = (n + hue / 30) % 12
    return lightness - reach * Math.max(-1, Math.min(k - 3, 9 - k, 1))
  })
}
function contrastWithWhite(color: number[]): number {
  const [red = 0, green = 0, blue = 0] = color.map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4))
  return 1.05 / (0.2126 * red + 0.7152 * green + 0.0722 * blue + 0.05)
}

/** Color of an instance without a picture. It depends on its name, and is as bright as its white letter allows. */
export function colorOf(name: string): string {
  const hue = hueOf(name)
  let lightness = 0.58
  while (contrastWithWhite(channels(hue, 0.78, lightness)) < 4.5) lightness -= 0.01
  return `#${channels(hue, 0.78, lightness)
    .map((c) => Math.round(c * 255).toString(16).padStart(2, '0'))
    .join('')}`
}
export const letterOf = (name: string): string => split(name.trim())[0]?.toUpperCase() ?? '?'

/** What an instance looks like before choosing anything. */
export const plain = (name: string): Recipe => ({
  colors: [colorOf(name)],
  angle: 135,
  letters: letterOf(name),
  ink: '#ffffff',
  symbol: null,
})

/** Text that came inside a file, so nothing is taken for granted. */
export function readRecipe(text: string): Recipe | null {
  try {
    const value = JSON.parse(text) as Partial<Record<keyof Recipe, unknown>> | null
    if (!value || typeof value !== 'object') return null
    const { colors, angle, letters, ink, symbol } = value
    const isColor = (one: unknown): one is string => typeof one === 'string' && COLOR.test(one)
    if (!Array.isArray(colors) || colors.length < 1 || colors.length > 2 || !colors.every(isColor)) return null
    if (typeof angle !== 'number' || !Number.isFinite(angle) || typeof letters !== 'string' || !isColor(ink)) return null
    return {
      colors: colors as Recipe['colors'],
      angle,
      letters: split(letters).slice(0, MAX_LETTERS).join(''),
      ink,
      symbol: typeof symbol === 'string' ? symbol : null,
    }
  } catch {
    return null
  }
}

/** The same as `linear-gradient` with that angle. */
export function gradientLine(angle: number, side: number): [x1: number, y1: number, x2: number, y2: number] {
  const turn = (angle * Math.PI) / 180
  const [x, y] = [Math.sin(turn), -Math.cos(turn)]
  const half = ((Math.abs(x) + Math.abs(y)) * side) / 2
  const middle = side / 2
  return [middle - x * half, middle - y * half, middle + x * half, middle + y * half]
}

export const background = ({ colors: [first, second], angle }: Pick<Recipe, 'colors' | 'angle'>): string =>
  second ? `linear-gradient(${angle}deg, ${first}, ${second})` : first

function smaller(large: HTMLCanvasElement): string {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = SMALL
  const context = canvas.getContext('2d')
  if (!context) return ''
  context.imageSmoothingQuality = 'high'
  context.drawImage(large, 0, 0, SMALL, SMALL)
  return canvas.toDataURL('image/png')
}
function sheet(): [HTMLCanvasElement, CanvasRenderingContext2D | null] {
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = LARGE
  return [canvas, canvas.getContext('2d')]
}

/** A drawing by itself, to choose it. */
export function pictureOf(symbol: Symbol, textures: Textures): string {
  const [canvas, context] = sheet()
  if (!context) return ''
  drawSymbol(context, symbol, textures, LARGE, 0.92)
  return smaller(canvas)
}

type Content = Pick<Recipe, 'letters' | 'ink' | 'symbol'>

function addContent(context: CanvasRenderingContext2D, { letters, ink, symbol: id }: Content, symbol: Symbol | undefined, textures: Textures): void {
  if (id) {
    if (symbol) drawSymbol(context, symbol, textures, LARGE, 0.74)
    return
  }
  if (!letters.trim()) return
  const size = LARGE * 0.48
  const font = (pixels: number): string => `800 ${pixels}px ${getComputedStyle(document.body).fontFamily}`
  context.font = font(size)
  const width = context.measureText(letters).width
  context.font = font(Math.min(size, (size * LARGE * 0.8) / width))
  context.fillStyle = ink
  context.textAlign = 'center'
  // The middle of what is drawn, not of the line: there are letters that go below it.
  const { actualBoundingBoxAscent: up, actualBoundingBoxDescent: low } = context.measureText(letters)
  context.fillText(letters, LARGE / 2, LARGE / 2 + (up - low) / 2)
}
function addBackground(context: CanvasRenderingContext2D, { colors: [first, second], angle }: Pick<Recipe, 'colors' | 'angle'>): void {
  let fill: string | CanvasGradient = first
  if (second) {
    fill = context.createLinearGradient(...gradientLine(angle, LARGE))
    fill.addColorStop(0, first)
    fill.addColorStop(1, second)
  }
  context.fillStyle = fill
  context.fillRect(0, 0, LARGE, LARGE)
}

/** Without its background, to put it over any of them. */
export function drawContent(content: Content, symbol: Symbol | undefined, textures: Textures): string {
  const [canvas, context] = sheet()
  if (!context) return ''
  addContent(context, content, symbol, textures)
  return smaller(canvas)
}

export function drawRecipe(recipe: Recipe, symbol: Symbol | undefined, textures: Textures): string {
  const [canvas, context] = sheet()
  if (!context) return ''
  addBackground(context, recipe)
  addContent(context, recipe, symbol, textures)
  return smaller(canvas)
}

/** Fills what is transparent in a picture. */
export async function paintUnder(address: string, recipe: Recipe): Promise<string> {
  const picture = new Image()
  picture.src = address
  await picture.decode()
  const [canvas, context] = sheet()
  if (!context) return address
  addBackground(context, recipe)
  context.imageSmoothingEnabled = false
  context.drawImage(picture, 0, 0, LARGE, LARGE)
  return smaller(canvas)
}
