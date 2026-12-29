/** Colors and search of the text editor. */

export type Shade = 'plain' | 'note' | 'key' | 'text' | 'value'
export interface Piece {
  text: string
  shade: Shade
}

/** What each kind of file is like. Anything else has no colors. */
const NOTES: Record<string, RegExp> = {
  json: /^\s*\/\/.*/,
  json5: /^\s*\/\/.*/,
  mcmeta: /^\s*\/\/.*/,
  toml: /^\s*#.*/,
  yml: /^\s*#.*/,
  yaml: /^\s*#.*/,
  properties: /^\s*[#!].*/,
  cfg: /^\s*[#;].*/,
  conf: /^\s*[#;].*/,
  ini: /^\s*[#;].*/,
  txt: /^\s*#.*/,
}
/** A name before `=` or `:`, a quoted text, a section, or a number or a constant. */
const PARTS =
  /("(?:[^"\\]|\\.)*"|[\w.\-/]+)(?=\s*[=:])|"(?:[^"\\]|\\.)*"|'(?:[^'\\]|\\.)*'|^\s*\[[^\]]*\]+|(?<![\w.])(?:-?\d+(?:\.\d+)?|true|false|null)(?![\w.])/g
/** A longer line would take too long, and nobody reads it. */
const MAX_LINE = 2000

export const kindOf = (path: string): string => {
  const ending = path.split('.').at(-1)?.toLowerCase() ?? ''
  return ending in NOTES ? ending : ''
}

/** Pieces of a line that together say exactly the same. */
export function paint(line: string, kind: string): Piece[] {
  if (!kind || line.length > MAX_LINE) return [{ text: line, shade: 'plain' }]
  if (NOTES[kind]?.test(line)) return [{ text: line, shade: 'note' }]
  const pieces: Piece[] = []
  let end = 0
  let named = false
  for (const found of line.matchAll(PARTS)) {
    const [text, name] = found
    // In JSON every name is a key; in the others only the first one of the line.
    const isKey: boolean = name !== undefined && (!named || kind.startsWith('json') || kind === 'mcmeta')
    if (name !== undefined && !isKey) continue
    if (found.index > end) pieces.push({ text: line.slice(end, found.index), shade: 'plain' })
    const quoted = /^["']/.test(text)
    const section = text.trimStart().startsWith('[')
    pieces.push({ text, shade: isKey || section ? 'key' : quoted ? 'text' : 'value' })
    named ||= isKey
    end = found.index + text.length
  }
  if (end < line.length || !pieces.length) pieces.push({ text: line.slice(end), shade: 'plain' })
  return pieces
}

/** Where a text appears, without looking at the capital letters. */
export function findAll(text: string, search: string, most = 10_000): number[] {
  if (!search) return []
  const found: number[] = []
  // Escaped, and with `i`, because lower case can change the length of a text.
  const pattern = new RegExp(search.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), 'gi')
  for (const { index } of text.matchAll(pattern)) {
    found.push(index)
    if (found.length === most) break
  }
  return found
}

/** Line and column of a position. */
export function placeOf(text: string, index: number): { line: number; column: number } {
  let line = 0
  let start = 0
  for (let next = text.indexOf('\n'); next >= 0 && next < index; next = text.indexOf('\n', start)) {
    line++
    start = next + 1
  }
  return { line, column: index - start }
}
