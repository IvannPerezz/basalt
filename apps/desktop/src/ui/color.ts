/** Hue in degrees, and saturation and value from 0 to 1. */
export type Hsv = [hue: number, saturation: number, value: number]

const part = (value: number): string => Math.round(value * 255).toString(16).padStart(2, '0')

export function toHex([hue, saturation, value]: Hsv): string {
  const channel = (n: number): string => {
    const k = (n + hue / 60) % 6
    return part(value - value * saturation * Math.max(0, Math.min(k, 4 - k, 1)))
  }
  return `#${channel(5)}${channel(3)}${channel(1)}`
}

/** A grey has no hue, so the one that was there stays. */
export function toHsv(hex: string, before = 0): Hsv {
  const [r = 0, g = 0, b = 0] = [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16) / 255)
  const high = Math.max(r, g, b)
  const range = high - Math.min(r, g, b)
  if (!range) return [before, 0, high]
  const sixth = high === r ? (g - b) / range : high === g ? (b - r) / range + 2 : (r - g) / range + 4
  return [(sixth * 60 + 360) % 360, range / high, high]
}

/** What someone writes, also in its short form and without `#`. */
export function readHex(text: string): string | null {
  const digits = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(text.trim())?.[1]?.toLowerCase()
  if (!digits) return null
  return `#${digits.length === 3 ? [...digits].map((digit) => digit + digit).join('') : digits}`
}
