import type {
  ContentItem,
  ContentList,
  ContentProject,
  ContentVersion,
  Hit,
  InstallPlan,
  ManualFile,
  PackPlan,
  ProjectKind,
  SearchQuery,
} from '../ipc/bindings'

type Values = Record<string, unknown>
const DAY = 86_400_000

/** Invented projects. */
const names: [ProjectKind, string, string][] = [
  ['mod', 'Farolillos', 'Faroles de papel que flotan y se apagan con la lluvia.'],
  ['mod', 'Piedra Viva', 'Rocas con musgo que crece despacio, estación a estación, y cambia según el bioma en el que las coloques.'],
  ['mod', 'Ligero', 'Menos trabajo para el procesador en mundos muy grandes.'],
  ['mod', 'Mochilas de Lona', 'Bolsas que se cosen y se tiñen.'],
  ['mod', 'Minimapa de Bolsillo', 'Un mapa pequeño, con brújula.'],
  ['mod', 'Trenes de Vapor', 'Vías, estaciones y horarios.'],
  ['resourcepack', 'Acuarela', 'Texturas pintadas a mano.'],
  ['resourcepack', 'Pan con Tomate', 'Solo cambia la comida.'],
  ['datapack', 'Una Vida', 'Si mueres, vuelves como fantasma.'],
  ['modpack', 'Valle Escondido', 'Exploración tranquila, con ruinas, mapas y cocina. Va bien en equipos modestos.'],
  ['shader', 'Amanecer', 'Luz cálida y sombras suaves.'],
]
const icon = (i: number) =>
  `data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="hsl(${(i * 67) % 360} 45% 38%)" d="M0 0h8v8H0z"/><path fill="hsl(${(i * 67 + 40) % 360} 70% 70%)" d="M2 ${1 + (i % 3)}h4v2H2zM3 5h2v2H3z"/></svg>`
export const hits: (Hit & { kind: ProjectKind })[] = Array.from({ length: 60 }, (_, i) => {
  const [kind, title, description] = names[i % names.length] ?? ['mod', '', '']
  return {
    source: 'modrinth' as const,
    kind,
    id: `p${i}`,
    title: i < names.length ? title : `${title} ${Math.floor(i / names.length) + 1}`,
    author: ['Alguien', 'Nadie', 'OtraPersona'][i % 3] ?? '',
    description,
    icon_url: icon(i),
    downloads: Math.round(9e7 / (i + 1) ** 1.6),
    follows: Math.round(4e4 / (i + 1)),
    updated: new Date(Date.now() - (i + 1) * 3 * DAY).toISOString(),
    categories: ['decoration', 'optimization', 'utility'].slice(i % 3),
  }
})
/** Invented plugins of servers. */
export const plugins: (Hit & { kind: ProjectKind })[] = (
  [
    ['Parcelas', 'Cada jugador protege su terreno.'],
    ['Copias', 'Guarda una copia del mundo cada noche.'],
    ['Mercadillo', 'Tiendas de jugadores, sin comandos.'],
    ['Buzón', 'Mensajes para quien no está conectado.'],
    ['Teleférico', 'Viajes rápidos entre estaciones.'],
  ] as const
).map(([title, description], i) => ({
  source: 'modrinth',
  kind: 'plugin',
  id: `s${i}`,
  title,
  author: 'Alguien',
  description,
  icon_url: icon(i + 20),
  downloads: Math.round(4e6 / (i + 1) ** 1.6),
  follows: Math.round(9e3 / (i + 1)),
  updated: new Date(Date.now() - (i + 1) * 5 * DAY).toISOString(),
  categories: ['utility', 'paper'],
}))
const versions = (project: string): ContentVersion[] =>
  Array.from({ length: 40 }, (_, i) => ({
    id: `${project}-${40 - i}`,
    project,
    name: `Versión ${40 - i}`,
    number: `1.${40 - i}.0`,
    channel: i % 9 === 0 ? 'beta' : 'release',
    games: i < 12 ? ['26.4.1'] : ['1.21.11', '1.21.10'],
    loaders: project.startsWith('s') ? ['bukkit', 'paper'] : i % 3 === 2 ? ['neoforge'] : ['fabric', 'quilt'],
    published: new Date(Date.now() - (i + 1) * 9 * DAY).toISOString(),
    downloads: 90_000 - i * 1000,
    files: [],
    dependencies: [
      { kind: 'required', project: 'p1' },
      { kind: 'optional', project: 'p4' },
      { kind: 'incompatible', project: 'p5' },
    ],
  }))
/** Some of the same ones, as if they were in the other source. */
const others = hits
  .filter((_, i) => i % 3 !== 1)
  .map((hit) => ({ ...hit, source: 'curseforge' as const, id: `curseforge:${hit.id.slice(1)}`, categories: ['Storage'] }))
const project = (id: string): ContentProject => {
  const hit = [...hits, ...others, ...plugins].find((one) => one.id === id) ?? hits[0]
  if (!hit) throw new Error(id)
  return {
    ...hit,
    body: '<h1>Un proyecto</h1><p>Un resumen de lo que hace.</p><p align="center"><strong>En el centro</strong></p><h2>Qué hace</h2><p>Texto de ejemplo con un <a href="https://example.com">enlace</a> y <code>código</code>.</p><ul><li>Uno</li><li>Dos</li></ul><blockquote><p>Una cita.</p></blockquote><table><thead><tr><th>Tecla</th><th>Acción</th></tr></thead><tbody><tr><td>B</td><td>Abrir</td></tr></tbody></table>',
    authors: [
      { name: hit.author, role: 'Owner', owner: true, picture: icon(3) },
      { name: 'Mina', role: 'Artist', owner: false },
      { name: 'Un nombre bastante largo para esta columna', role: 'Developer', owner: false },
    ],
    published: new Date(Date.now() - 1900 * DAY).toISOString(),
    license: { name: 'MIT License', url: 'https://example.com/license' },
    // One of them is both things.
    kinds: hit.id === 's2' ? ['mod', 'plugin'] : [hit.kind],
    games: ['26.4.1', '26.4', '26.3', '1.21.11', '1.21.10', '1.20.1'],
    loaders: hit.id === 's2' ? ['bukkit', 'bungeecord', 'fabric', 'folia', 'forge', 'neoforge', 'paper', 'purpur', 'quilt', 'spigot', 'velocity', 'waterfall'] : hit.kind === 'plugin' ? ['bukkit', 'paper'] : ['fabric', 'quilt'],
    environments: ['client', 'server', 'both'],
    gallery: [1, 2, 3].map((i) => ({ url: icon(i), full_url: icon(i), title: `Imagen ${i}` })),
    links: [
      { kind: 'page', url: 'https://example.com' },
      { kind: 'source', url: 'https://example.com/source' },
      { kind: 'discord', url: 'https://example.com/chat' },
    ],
  }
}
const item = (i: number, more: Partial<ContentItem> = {}): ContentItem => {
  const hit = hits[i]
  if (!hit) throw new Error(String(i))
  const [folder, end] = hit.kind === 'mod' ? ['mods', 'jar'] : [`${hit.kind}s`, 'zip']
  const file = `${hit.title.toLowerCase().replaceAll(' ', '-')}-1.30.0.${end}`
  return {
    path: `${folder}/${file}`,
    file,
    kind: hit.kind,
    title: hit.title,
    version: '1.30.0',
    enabled: true,
    locked: false,
    from_pack: false,
    size: 900_000 + i * 70_000,
    modified: Math.floor(Date.now() / 1000) - i * 5000,
    icon_url: hit.icon_url ?? null,
    project: hit.id,
    version_id: `${hit.id}-30`,
    ...more,
  }
}

const lists = new Map<string, ContentList>()
const previous = new Map<string, ContentItem[]>()
function listOf(id: unknown): ContentList {
  const known = lists.get(id as string)
  if (known) return known
  const items = id === 'bosque' ? hits.flatMap((_, i) => (i % 2 ? [] : [item(i, { enabled: i !== 4, locked: i === 2 })])) : []
  if (items.length) items.push(item(1, { path: 'mods/mio.jar', file: 'mio.jar', title: 'mio.jar', project: null, icon_url: null, version: null }))
  const list = { items, unknown: false }
  lists.set(id as string, list)
  return list
}
function change(id: unknown, kind: 'install' | 'update' | 'remove' | 'import' | 'pack', titles: string[], items: ContentItem[]): ContentList {
  previous.set(id as string, listOf(id).items)
  const list = { items, unknown: false, last: { kind, at: Date.now() / 1000, titles } }
  lists.set(id as string, list)
  return list
}
const reference = (id: string) => {
  const { title, icon_url = null } = project(id)
  return { id, title, icon_url }
}
export function plan(ids: string[]): InstallPlan {
  const first = reference(ids[0] ?? 'p0')
  return {
    items: [
      ...ids.map((id) => ({
        project: reference(id),
        kind: project(id).kinds[0] ?? 'mod',
        version: `${id}-39`,
        number: '1.39.0',
        channel: 'release' as const,
        size: 1.2e6,
        manual: id.startsWith('curseforge:'),
      })),
      ...(ids.includes('p1') || ids[0]?.startsWith('s')
        ? []
        : [
            {
              project: reference('p1'),
              kind: 'mod' as const,
              version: 'p1-40',
              number: '1.40.0',
              channel: 'beta' as const,
              size: 4e5,
              manual: false,
              needed_by: first.title,
            },
          ]),
    ],
    optional: ids.includes('p4') || ids[0]?.startsWith('s') ? [] : [{ project: reference('p4'), kind: 'mod', wanted_by: first.title }],
    problems: ids.includes('p5') ? [{ kind: 'conflict', project: first.title, with: 'Piedra Viva' }] : [],
  }
}

const packPlan = (update: boolean): PackPlan => ({
  id: 'plan',
  link: { title: 'Valle Escondido', number: '2.4.0', project: 'p9', version: 'p9-39', channel: 'release', icon_url: icon(9) },
  summary: 'Exploración tranquila, con ruinas, mapas y cocina.',
  game: '26.4.1',
  loader: { kind: 'fabric', version: '0.20.1' },
  items: hits
    .filter((hit) => hit.kind === 'mod')
    .slice(0, update ? 8 : 40)
    .map((hit, i) => ({
      path: `mods/${hit.id}.jar`,
      title: hit.title,
      icon_url: hit.icon_url ?? null,
      kind: 'mod',
      action: update ? (i % 4 === 2 ? 'add' : i % 4 === 3 ? 'remove' : 'update') : 'add',
      from: update && i % 4 !== 2 ? '1.30.0' : null,
      to: update && i % 4 === 3 ? null : '1.39.0',
      optional: !update && i > 1 && i < 4,
      inside: i === 5,
      manual: !update && i > 3 && i < 7 ? `curseforge:${hit.id.slice(1)}-39` : null,
    })),
  others: update ? 3 : 128,
  kept: update ? ['config/minimapa.json', 'options.txt'] : [],
  download: 8.4e7,
})

let waiting: ManualFile[] = []
let looks = 0

export const contentAnswers: Record<string, (values: Values) => unknown> = {
  search_content: ({ source, query }) => {
    const { kind, text, offset, limit } = query as SearchQuery
    const mixed = hits.flatMap((hit) => [hit, ...others.filter((one) => one.title === hit.title)])
    const all = kind === 'plugin' ? plugins : source === 'modrinth' ? hits : source === 'curseforge' ? others : mixed
    const found = all.filter((hit) => hit.kind === kind && hit.title.toLowerCase().includes(text.toLowerCase()))
    return { hits: found.slice(offset, offset + limit), total: found.length }
  },
  wait_for_files: ({ versions: ids }) => {
    waiting = (ids as string[]).map((version, i) => {
      const { title } = project(version.split('-')[0] ?? '')
      return { version, title, file: `${title.toLowerCase().replaceAll(' ', '-')}.jar`, size: 1.2e6 * (i + 1), page: 'https://example.com', ready: false }
    })
    looks = 0
    return waiting
  },
  look_for_files: () => {
    looks++
    waiting = waiting.map((one, i) => ({ ...one, ready: looks > 3 * (i + 1) }))
    return waiting
  },
  content_categories: () => [
    ...['adventure', 'decoration', 'food', 'optimization', 'storage', 'utility', 'worldgen'].map((name) => ({
      name,
      kind: 'mod',
      group: 'categories',
    })),
    ...['16x', '32x', '512x+'].map((name) => ({ name, kind: 'resourcepack', group: 'resolutions' })),
    ...['low', 'medium', 'high'].map((name) => ({ name, kind: 'shader', group: 'performance impact' })),
  ],
  project: ({ id }) => project(id as string),
  project_names: ({ ids }) => (ids as string[]).map(reference),
  project_versions: ({ id }) => versions(id as string),
  project_version: ({ id }) => ({
    ...versions((id as string).split('-')[0] ?? '')[0],
    changelog: '<ul><li>Arreglado un fallo de ejemplo</li><li>Va algo más rápido</li></ul>',
  }),
  project_changes: ({ ids }) =>
    (ids as string[]).map((id, i) => ({
      id,
      changelog: i % 7 === 6 ? null : `<ul><li>Cambio ${Math.floor(i / 2)}</li><li>Va algo más rápido</li></ul>`,
    })),
  content: ({ id }) => listOf(id),
  identify_content: ({ id }) => listOf(id),
  worlds: () => ['Mundo nuevo', 'Pruebas'],
  plan_content: ({ requests }) => plan((requests as { project: string }[]).map((one) => one.project)),
  install_content: ({ id, chosen }) => {
    const wanted = (chosen as { version: string }[]).map(({ version }) => version.split('-')[0] ?? '')
    const fresh = wanted.map((one) => item(Number(one.slice(1)), { version: '1.39.0', version_id: `${one}-39` }))
    const rest = listOf(id).items.filter((one) => !wanted.includes(one.project ?? ''))
    return change(id, 'install', fresh.map((one) => one.title), [...rest, ...fresh])
  },
  check_updates: ({ id }) =>
    listOf(id)
      .items.filter((one) => one.project && !one.locked && one.version === '1.30.0')
      .slice(0, 5)
      .map((one, i) => ({
        path: one.path,
        world: null,
        kind: one.kind,
        project: { id: one.project, title: one.title, icon_url: one.icon_url },
        from: one.version,
        version: `${one.project}-39`,
        number: '1.39.0',
        channel: 'release',
        changelog:
          i === 2
            ? null
            : '<h2>Novedades</h2><ul><li>Arreglado un fallo de ejemplo al cambiar de mundo</li><li>Va algo más rápido</li><li>Textos nuevos</li></ul>',
        held_by: i === 1 ? 'Farolillos' : null,
      })),
  enable_content: ({ id, paths, enabled }) => {
    const list = listOf(id)
    const items = list.items.map((one) =>
      (paths as string[]).includes(one.path) ? { ...one, enabled: enabled as boolean } : one,
    )
    lists.set(id as string, { ...list, items })
    return listOf(id)
  },
  group_content: ({ id, paths, name }) => {
    for (const item of listOf(id).items) if ((paths as string[]).includes(item.path)) item.group = name as string | null
    return listOf(id)
  },
  lock_content: ({ id, path, locked }) => {
    const list = listOf(id)
    const items = list.items.map((one) => (one.path === path ? { ...one, locked: locked as boolean } : one))
    lists.set(id as string, { ...list, items })
    return listOf(id)
  },
  remove_content: ({ id, paths }) => {
    const [gone, rest] = [true, false].map((is) =>
      listOf(id).items.filter((one) => (paths as string[]).includes(one.path) === is),
    )
    return change(id, 'remove', (gone ?? []).map((one) => one.title), rest ?? [])
  },
  undo_content: ({ id }) => {
    lists.set(id as string, { items: previous.get(id as string) ?? [], unknown: false })
    return listOf(id)
  },
  plan_game: ({ id }) => ({
    plan: { ...plan(['p0']), optional: [] },
    kept: listOf(id).items.slice(6, 12).map((one) => one.title),
    incompatible: listOf(id).items.slice(3, 5).map(({ path, title }) => ({ path, title })),
    unknown: ['mio.jar'],
  }),
  change_game: ({ id }) => listOf(id),
  plan_pack: ({ instance }) => new Promise((done) => setTimeout(() => done(packPlan(Boolean(instance))), 700)),
  close_pack: () => null,
  pack_update: () => ({ ...versions('p9')[1], number: '2.4.0' }),
  update_pack: ({ id }) => change(id, 'pack', ['Valle Escondido'], listOf(id).items),
  export_choices: () => ({
    entries: [
      { name: 'config', folder: true, size: 2.1e6, usual: true },
      { name: 'mods', folder: true, size: 9.4e7, usual: true },
      { name: 'saves', folder: true, size: 3.1e8, usual: false },
      { name: 'options.txt', folder: false, size: 5200, usual: false },
    ],
    copied: ['mio.jar'],
  }),
  export_pack: () => true,
  take_opening: () => null,
  choose: ({ choice }) => (choice === 'content' ? [] : [`C:\\Ejemplo\\valle.mrpack`]),
  other_instances: ({ folder }) => ({ launcher: 'curse_forge', folder, items: [] }),
  other_launchers: () => [
    {
      launcher: 'prism',
      folder: 'C:\\Prism',
      items: [
        { id: 'a', name: 'Torre de magia', game: '1.20.1', loader: { kind: 'forge', version: '47.2.0' }, mods: 112, options: {} },
        {
          id: 'b',
          name: 'Pruebas',
          game: '1.21.11',
          loader: { kind: 'fabric', version: '0.20.1' },
          mods: 1,
          options: { hooks: { before: 'copia.exe --mundos', wrapper: '', after: '' } },
        },
      ],
    },
    { launcher: 'official', folder: 'C:\\Minecraft', items: [{ id: 'c', name: 'Minecraft', game: '26.4.1', mods: 0, options: {} }] },
  ],
}
