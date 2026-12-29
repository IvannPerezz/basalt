import { ref } from 'vue'

import type { Level, Line, LogKind } from '../ipc/bindings'

export const LEVELS = ['error', 'warn', 'info', 'debug'] as const satisfies readonly Level[]

/** File that the logs panel must open next, asked from another place of the page. */
export const wanted = ref<{ kind: LogKind; name: string }>()
export function openReport(name: string): void {
  wanted.value = { kind: 'crash_report', name }
}

/** A row of the console. Texts with several lines take several rows. */
export interface Row {
  level: Level
  time: number | null
  text: string
}

export function toRows(lines: readonly Line[]): Row[] {
  return lines.flatMap(({ level, time, text }) =>
    text
      .replaceAll('\t', '    ')
      .split(/\r?\n/)
      .map((part, i) => ({ level, time: i === 0 ? (time ?? null) : null, text: part })),
  )
}

/** Keeps the newest rows, so an endless log does not fill the memory. */
export const LIMIT = 50_000
export function append(rows: readonly Row[], more: readonly Row[]): Row[] {
  const all = [...rows, ...more]
  return all.length > LIMIT ? all.slice(all.length - LIMIT) : all
}

export function filterRows(rows: readonly Row[], levels: ReadonlySet<Level>, search: string): readonly Row[] {
  const text = search.trim().toLowerCase()
  if (!text && levels.size === LEVELS.length) return rows
  return rows.filter((row) => levels.has(row.level) && (!text || row.text.toLowerCase().includes(text)))
}
