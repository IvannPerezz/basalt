import type { ComposerTranslation } from 'vue-i18n'

import type { ContentChange, ContentItem } from '../ipc/bindings'

export const ORDERS = ['name', 'recent', 'size'] as const
export type Order = (typeof ORDERS)[number]

export function arrange(
  items: readonly ContentItem[],
  search: string,
  state: 'all' | 'on' | 'off',
  order: Order,
  /** Without a name, all of them. */
  group = '',
): ContentItem[] {
  const text = search.trim().toLowerCase()
  const found = items.filter(
    (item) =>
      (!group || item.group === group) &&
      (state === 'all' || item.enabled === (state === 'on')) &&
      (!text || `${item.title}\n${item.file}`.toLowerCase().includes(text)),
  )
  return found.sort((a, b) => {
    if (order === 'recent' && a.modified !== b.modified) return b.modified - a.modified
    if (order === 'size' && a.size !== b.size) return b.size - a.size
    return a.title.localeCompare(b.title, undefined, { sensitivity: 'base' })
  })
}

export function groupsOf(items: readonly ContentItem[]): string[] {
  const names = new Set(items.flatMap(({ group }) => group ?? []))
  return [...names].sort((a, b) => a.localeCompare(b, undefined, { sensitivity: 'base' }))
}

/** The rows that are chosen after a click on `path`. `last` is where a range starts. */
export function pick(
  before: ReadonlySet<string>,
  paths: readonly string[],
  path: string,
  last: string,
  range: boolean,
  add: boolean,
): Set<string> {
  const [from, to] = [paths.indexOf(last), paths.indexOf(path)]
  if (range && from >= 0) {
    const some = paths.slice(Math.min(from, to), Math.max(from, to) + 1)
    return new Set(add ? [...before, ...some] : some)
  }
  if (!add) return before.size === 1 && before.has(path) ? new Set() : new Set([path])
  const next = new Set(before)
  if (!next.delete(path)) next.add(path)
  return next
}

/** What undoing the last change would take back. */
export function undoText(change: ContentChange | null | undefined, t: ComposerTranslation): string {
  if (!change) return ''
  const [first, ...rest] = change.titles
  const names = first ? (rest.length ? t('content.and_more', { name: first, count: rest.length }) : first) : ''
  return t(`content.change.${change.kind}`, { names })
}
