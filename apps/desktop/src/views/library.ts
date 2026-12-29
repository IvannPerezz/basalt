import type { LoaderChoice } from '../instance/loaders'
import type { InstanceView } from '../ipc/bindings'
import { lastUsed } from '../stores/instances'

export type Order = 'recent' | 'name' | 'created' | 'played'

const orders: Record<Order, (a: InstanceView, b: InstanceView) => number> = {
  recent: (a, b) => lastUsed(b) - lastUsed(a),
  name: (a, b) => a.name.localeCompare(b.name, undefined, { numeric: true }),
  created: (a, b) => b.created_at - a.created_at,
  played: (a, b) => b.played_seconds - a.played_seconds,
}

/** How the instances are placed. The first one is the default. */
export const layouts = ['columns', 'rows', 'tiles'] as const
export type Layout = (typeof layouts)[number]

/** Limits of the size of the instances. 1 is the normal one. */
export const smallest = 0.7
export const biggest = 1.8
export type Sizes = Record<Layout, number>

/** Reads the saved size of each layout. Anything missing or damaged is the normal size. */
export function parseSizes(saved: string | null): Sizes {
  let values: Partial<Record<string, unknown>> = {}
  try {
    values = Object(JSON.parse(saved ?? '{}')) as typeof values
  } catch {
    // Damaged: the normal sizes are enough.
  }
  const size = (layout: Layout) => {
    const value = values[layout]
    return typeof value === 'number' ? Math.min(Math.max(value, smallest), biggest) : 1
  }
  return { columns: size('columns'), rows: size('rows'), tiles: size('tiles') }
}

export interface Shelf {
  /** Empty for the instances without a group. */
  name: string
  items: InstanceView[]
}

const plain = (text: string) =>
  text
    .normalize('NFD')
    .replace(/\p{Diacritic}/gu, '')
    .toLowerCase()

/** Instances that match, in order and by group. Those without a group go last. */
export function arrange(
  instances: readonly InstanceView[],
  { search, order, loaders }: { search: string; order: Order; loaders: readonly LoaderChoice[] },
): Shelf[] {
  const words = plain(search).split(/\s+/).filter(Boolean)
  const shelves = new Map<string, InstanceView[]>()
  const chosen = instances.filter((instance) => {
    const loader = instance.loader?.kind ?? 'vanilla'
    const text = plain(`${instance.name} ${loader} ${instance.game}`)
    return (!loaders.length || loaders.includes(loader)) && words.every((word) => text.includes(word))
  })
  for (const instance of chosen.sort(orders[order])) {
    const name = instance.group ?? ''
    shelves.set(name, [...(shelves.get(name) ?? []), instance])
  }
  return [...shelves]
    .map(([name, items]) => ({ name, items }))
    .sort((a, b) => Number(!a.name) - Number(!b.name) || a.name.localeCompare(b.name))
}
