import { reactive } from 'vue'

import type { InstanceView, SearchQuery, Sort } from '../ipc/bindings'
import { modLoaders, type Shelf } from './kinds'
import type { Choice } from './sources'

export const PAGE = 20
export const SORTS = ['relevance', 'downloads', 'follows', 'newest', 'updated'] as const satisfies readonly Sort[]

export interface Filters {
  text: string
  sort: Sort
  page: number
  /** Nothing means any. */
  game: string
  loaders: string[]
  categories: string[]
  clientOnly: boolean
  openSource: boolean
}

/** Kept while the app is open, so going back from a project shows the same results. */
export const filters = reactive<Filters>({
  text: '',
  sort: 'relevance',
  page: 0,
  game: '',
  loaders: [],
  categories: [],
  clientOnly: false,
  openSource: false,
})

/**
 * The version and the loader of an instance replace the ones of the filters. What only Modrinth
 * understands is left out when others are asked too, because its screen does not show it.
 */
export function toQuery(
  kind: Shelf,
  { text, sort, page, game, loaders, categories, clientOnly, openSource }: Filters,
  instance?: Pick<InstanceView, 'game' | 'loader'>,
  source: Choice = 'modrinth',
): SearchQuery {
  const modrinth = source === 'modrinth'
  const own = modrinth || game ? loaders : []
  const chosen = instance && kind === 'mod' ? modLoaders(instance) : own
  return {
    text: text.trim(),
    kind,
    sort,
    offset: page * PAGE,
    limit: PAGE,
    games: instance ? [instance.game] : game ? [game] : [],
    loaders: chosen,
    categories: source === 'both' ? [] : categories,
    client_only: modrinth && clientOnly && kind === 'mod',
    open_source: modrinth && openSource,
  }
}
