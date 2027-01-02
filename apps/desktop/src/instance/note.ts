/** Notes inside a PNG. An icon keeps how it was made in one of them, so there is nothing else to save. */

const HEAD = 'data:image/png;base64,'
const KEY = 'icon-recipe'
/** The signature and the first part, which always has the same length. */
const START = 33

const table = Array.from({ length: 256 }, (_, n) => {
  let value = n
  for (let bit = 0; bit < 8; bit++) value = value & 1 ? 0xedb88320 ^ (value >>> 1) : value >>> 1
  return value >>> 0
})
export const crc32 = (bytes: Uint8Array): number =>
  (bytes.reduce((sum, byte) => (table[(sum ^ byte) & 255] ?? 0) ^ (sum >>> 8), 0xffffffff) ^ 0xffffffff) >>> 0

const toBytes = (text: string): Uint8Array => Uint8Array.from(text, (c) => c.charCodeAt(0))
function toText(bytes: Uint8Array): string {
  let text = ''
  for (const byte of bytes) text += String.fromCharCode(byte)
  return text
}

/** These notes only have plain letters, so the others are written with their number. */
const safe = (text: string): string => text.replace(/[^ -~]/g, (c) => `\\u${c.charCodeAt(0).toString(16).padStart(4, '0')}`)

/** `note` has to be JSON. */
export function withNote(picture: string, note: string): string {
  if (!picture.startsWith(HEAD)) return picture
  const bytes = toBytes(atob(picture.slice(HEAD.length)))
  const body = toBytes(`tEXt${KEY}\0${safe(note)}`)
  const chunk = new Uint8Array(body.length + 8)
  const view = new DataView(chunk.buffer)
  view.setUint32(0, body.length - 4)
  chunk.set(body, 4)
  view.setUint32(body.length + 4, crc32(body))
  return HEAD + btoa(toText(bytes.slice(0, START)) + toText(chunk) + toText(bytes.slice(START)))
}

export function noteOf(picture: string | null | undefined): string | null {
  if (!picture?.startsWith(HEAD)) return null
  const bytes = toBytes(atob(picture.slice(HEAD.length)))
  const view = new DataView(bytes.buffer)
  for (let at = 8; at + 12 <= bytes.length; ) {
    const length = view.getUint32(at)
    const text = toText(bytes.slice(at + 4, at + 8 + length))
    if (text.startsWith(`tEXt${KEY}\0`)) return text.slice(KEY.length + 5)
    at += length + 12
  }
  return null
}
