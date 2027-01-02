/** Radians that a player is turned at first: all of them look to the left. */
export const START = -0.45

/** Larger than what is seen, so the pixels of the skin have clean edges also in a small window. */
const DETAIL = 2
const MOST = 3200

/** Gives a canvas the pixels that it needs. Returns false if it already had them. */
export function fit(canvas: HTMLCanvasElement): boolean {
  const { clientWidth, clientHeight } = canvas
  const scale = Math.min(devicePixelRatio * DETAIL, MOST / Math.max(clientWidth, clientHeight, 1))
  const [width, height] = [Math.round(clientWidth * scale), Math.round(clientHeight * scale)]
  if (canvas.width === width && canvas.height === height) return false
  canvas.width = width
  canvas.height = height
  return true
}
