import type { ContentItem, ContentList, PluginServer, ServerForm } from '../ipc/bindings'
import { hits, plan, plugins } from './exampleContent'

type Values = Record<string, unknown>
const DAY = 86_400

const plugin = (i: number, more: Partial<ContentItem> = {}): ContentItem => {
  const { id = '', title = '', icon_url = null } = plugins[i] ?? {}
  const file = `${title.replaceAll(' ', '')}-1.30.0.jar`
  return {
    path: `plugins/${file}`,
    file,
    kind: 'plugin',
    title,
    version: '1.30.0',
    enabled: true,
    locked: false,
    from_pack: false,
    size: 900_000 + i * 70_000,
    modified: Math.floor(Date.now() / 1000) - i * DAY,
    icon_url,
    project: id,
    version_id: `${id}-30`,
    ...more,
  }
}

/** Invented servers and their plugins. */
export function serverAnswers(): Record<string, (values: Values) => unknown> {
  const server = (id: string, name: string, software: PluginServer['software'], game?: string): PluginServer => {
    const folder = `D:\\Servidores\\${id}`
    return { id, name, folder, plugins: `${folder}\\plugins`, software, ...(game && { game }) }
  }
  let servers = [
    server('supervivencia', 'Supervivencia', 'paper', '26.4.1'),
    server('creativo', 'Creativo', 'purpur', '1.21.11'),
    server('entrada', 'Entrada', 'velocity'),
  ]
  const own = plugin(0, { path: 'plugins/Mio.jar', file: 'Mio.jar', title: 'Mio', project: null, icon_url: null, version: '0.3' })
  const lists = new Map<unknown, ContentList>([
    ['supervivencia', { items: [plugin(0), plugin(1), plugin(3, { enabled: false }), own], unknown: false }],
  ])
  const before = new Map<unknown, ContentItem[]>()
  const listOf = (id: unknown): ContentList => lists.get(id) ?? { items: [], unknown: false }
  function change(id: unknown, kind: 'install' | 'remove' | 'import', titles: string[], items: ContentItem[]): ContentList {
    before.set(id, listOf(id).items)
    const list = { items, unknown: false, last: { kind, at: Date.now() / 1000, titles } }
    lists.set(id, list)
    return list
  }
  return {
    plugin_servers: () => servers,
    guess_server: ({ folder }) => ({ name: 'Nuevo', plugins: `${String(folder)}\\plugins`, software: 'paper', game: '26.4.1' }),
    save_plugin_server: ({ id, form }) => {
      const saved = { ...(form as ServerForm), id: (id as string | null) ?? `s${servers.length}` }
      servers = [...servers.filter((one) => one.id !== saved.id), saved]
      return saved
    },
    forget_plugin_server: ({ id }) => void (servers = servers.filter((one) => one.id !== id)),
    plugins: ({ id }) => listOf(id),
    identify_plugins: ({ id }) => listOf(id),
    plan_plugins: ({ requests }) => plan((requests as { project: string }[]).map((one) => one.project)),
    install_plugins: ({ id, chosen }) => {
      const ids = (chosen as { version: string }[]).map(({ version }) => version.split('-')[0])
      const fresh = plugins.flatMap((hit, i) => (ids.includes(hit.id) ? plugin(i, { version: '1.39.0', version_id: `${hit.id}-39` }) : []))
      const rest = listOf(id).items.filter((one) => !ids.includes(one.project ?? ''))
      return change(id, 'install', fresh.map((one) => one.title), [...rest, ...fresh])
    },
    import_plugins: ({ id }) => change(id, 'import', ['Mio'], [...listOf(id).items, own]),
    enable_plugins: ({ id, paths, enabled }) => {
      const list = listOf(id)
      const wanted = paths as string[]
      const items = list.items.map((one) => (wanted.includes(one.path) ? { ...one, enabled: Boolean(enabled) } : one))
      lists.set(id, { ...list, items })
      return lists.get(id)
    },
    remove_plugins: ({ id, paths }) => {
      const gone = (one: ContentItem) => (paths as string[]).includes(one.path)
      const { items } = listOf(id)
      return change(id, 'remove', items.filter(gone).map((one) => one.title), items.filter((one) => !gone(one)))
    },
    plugin_updates: ({ id }) =>
      listOf(id)
        .items.filter((one) => one.project && one.version === '1.30.0')
        .map(({ path, project, title, icon_url }) => ({
          path,
          kind: 'plugin',
          project: { id: project, title, icon_url },
          from: '1.30.0',
          version: `${project ?? ''}-39`,
          number: '1.39.0',
          channel: 'release',
          published: hits[0]?.updated ?? '',
          size: 1.2e6,
          changelog: '<ul><li>Funciona con la versión nueva.</li></ul>',
        })),
    undo_plugins: ({ id }) => {
      lists.set(id, { items: before.get(id) ?? [], unknown: false })
      return lists.get(id)
    },
  }
}
