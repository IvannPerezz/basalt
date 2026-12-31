import type { SkinVariant } from '../ipc/bindings'
import { load, type Matrix, type PartName } from './model'
import { createScene, type Scene } from './scene'

export interface Shot {
  texture: string
  variant: SkinVariant
  cape: string | null
  yaw: number
  pose: (part: PartName) => Matrix
}
/** One part of the GPU for all the pictures: a browser only gives about sixteen. */
let studio: { canvas: HTMLCanvasElement; scene: Scene } | undefined
let broken = false

function open(): typeof studio {
  if (studio || broken) return studio
  const canvas = document.createElement('canvas')
  const scene = createScene(canvas)
  if (!scene) {
    broken = true
    return undefined
  }
  // The system can take it away. The next picture starts again.
  canvas.addEventListener('webglcontextlost', () => (studio = undefined), { once: true })
  return (studio = { canvas, scene })
}

/** Color of the clothes, to light what is behind the player. */
export async function clothes(texture: string): Promise<string | undefined> {
  const image = await load(texture)
  const context = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d')
  if (!context) return undefined
  context.imageSmoothingQuality = 'high'
  // The front of the body.
  context.drawImage(image, 20, 20, 8, 12, 0, 0, 1, 1)
  const [r, g, b] = context.getImageData(0, 0, 1, 1).data
  return `rgb(${r} ${g} ${b})`
}

/** Draws a player on a normal canvas. Returns false if there is no 3D, or it is no longer wanted. */
export async function shoot(target: HTMLCanvasElement, shot: Shot, wanted: () => boolean): Promise<boolean> {
  const [skin, cape] = await Promise.all([load(shot.texture), shot.cape ? load(shot.cape).catch(() => undefined) : undefined])
  const place = open()
  const context = target.getContext('2d')
  if (!wanted() || !place || !context) return false
  // From here nothing waits, so two pictures are never mixed.
  const { canvas, scene } = place
  if (canvas.width !== target.width || canvas.height !== target.height) {
    canvas.width = target.width
    canvas.height = target.height
  }
  scene.shape(shot.variant)
  scene.paint('skin', skin)
  scene.paint('cape', cape)
  scene.draw(target.width, target.height, { yaw: shot.yaw, pitch: 0, pose: shot.pose })
  context.clearRect(0, 0, target.width, target.height)
  context.drawImage(canvas, 0, 0)
  return true
}
