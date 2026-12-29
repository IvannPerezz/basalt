const LOADER = 'fabric|quilt|neoforge|forge'

/**
 * Authors repeat the game and the loader in the number: "mc1.21.1-0.8.15-fabric". The instance
 * already says both, so only "0.8.15" is left. If nothing else is left, the number stays as it is.
 */
export function shortVersion(number: string, game: string): string {
  const extra = new RegExp(`^(?:mc\\d[\\w.]*|${LOADER}|${game.replaceAll('.', '\\.')})$`, 'i')
  let text = ''
  // Each part keeps the separator before it, except the first one.
  for (const [part, , word = ''] of number.matchAll(/([-+_ ]?)([^-+_ ]+)/g)) {
    if (!extra.test(word)) text += text ? part : word
  }
  return /\d/.test(text) ? text : number
}

/** Both numbers short, unless that hides the difference. */
export function versionStep(from: string, to: string, game: string): [string, string] {
  const [a, b] = [shortVersion(from, game), shortVersion(to, game)]
  return a === b ? [from, to] : [a, b]
}

/** A couple of lines of what changes. Lists say it better than the titles around them. */
export function summary(html: string): string {
  const page = new DOMParser().parseFromString(html, 'text/html')
  const pick = (selector: string) =>
    [...page.querySelectorAll(selector)]
      .map((one) => (one.textContent ?? '').replace(/\s+/g, ' ').trim())
      .filter(Boolean)
  const lines = pick('li:not(:has(li))')
  return (lines.length ? lines : pick('p')).slice(0, 3).join(' · ').slice(0, 240)
}
