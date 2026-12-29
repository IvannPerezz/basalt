const SIDE = 128

/** The picture is drawn again as a small square PNG, so nothing else in the file is kept. */
function draw(picture: CanvasImageSource, width: number, height: number): string | null {
  const side = Math.min(width, height)
  const canvas = document.createElement('canvas')
  canvas.width = canvas.height = SIDE
  const context = canvas.getContext('2d')
  if (!context || !side) return null
  // Pixel art must not become blurry.
  context.imageSmoothingEnabled = side > SIDE
  context.imageSmoothingQuality = 'high'
  context.drawImage(picture, (width - side) / 2, (height - side) / 2, side, side, 0, 0, SIDE, SIDE)
  return canvas.toDataURL('image/png')
}

/** Rejects if it is not a picture. */
export async function iconFromFile(file: Blob): Promise<string | null> {
  const picture = await createImageBitmap(file)
  return draw(picture, picture.width, picture.height)
}

/** For the picture of a project or of another launcher. Without it there is simply no icon. */
export async function iconFromUrl(url: string | null | undefined): Promise<string | null> {
  if (!url) return null
  const picture = new Image()
  picture.crossOrigin = 'anonymous'
  picture.src = url
  try {
    await picture.decode()
    return draw(picture, picture.naturalWidth, picture.naturalHeight)
  } catch {
    return null
  }
}
