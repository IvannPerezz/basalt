import { emit } from '@tauri-apps/api/event'
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'

import type { Account, CurseForgeKey, InstanceView, Line, Screenshot, Server, Settings, World } from '../ipc/bindings'

import { contentAnswers } from './exampleContent'
import { serverAnswers } from './exampleServers'
import { skinAnswers } from './exampleSkins'

/** Not the skin of anybody. */
const FACE =
  'data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8"><path fill="%23c68a5e" d="M0 0h8v8H0z"/><path fill="%233b2417" d="M0 0h8v2H0zM0 2h1v2H0zM7 2h1v2H7zM2 6h4v1H2z"/><path fill="%23fff" d="M1 4h1v1H1zM6 4h1v1H6z"/><path fill="%233a4fa0" d="M2 4h1v1H2zM5 4h1v1H5z"/></svg>'

/**
 * Invented data to look at the screens in a normal browser during development. Nothing is
 * installed or played, and the released app does not contain it.
 */
export function startExamples(): void {
  mockWindows('main')
  const now = Math.floor(Date.now() / 1000)
  const make = (id: string, name: string, more: Partial<InstanceView>): InstanceView => ({
    id,
    name,
    game: '26.4.1',
    options: {},
    installed: true,
    created_at: now - 900_000,
    played_seconds: 0,
    ...more,
  })
  let list: InstanceView[] = [
    make('bosque', 'Bosque tranquilo', {
      loader: { kind: 'fabric', version: '0.20.1' },
      last_played: now - 5400,
      played_seconds: 48_300,
    }),
    make('tecnico', 'Técnico', {
      loader: { kind: 'neoforge', version: '26.4.1.7-beta' },
      last_played: now - 90_000,
      played_seconds: 9_000,
      crash: {
        cause: {
          type: 'dependencies',
          problems: [{ by: 'create', needs: 'flywheel', version: '1.0.5', missing: true }],
        },
        code: 1,
      },
    }),
    make('valle', 'Valle Escondido', {
      loader: { kind: 'fabric', version: '0.20.1' },
      pack: { title: 'Valle Escondido', number: '2.3.1', project: 'p9', version: 'p9-30', channel: 'release' },
    }),
    make('amigos', 'Survival con amigos', { group: 'Con amigos', last_played: now - 700_000, played_seconds: 420 }),
    make('clasico', 'Clásico 1.8.9', {
      game: '1.8.9',
      loader: { kind: 'forge', version: '11.15.1.2318' },
      group: 'Con amigos',
      installed: false,
    }),
  ]
  let curseforgeKey: CurseForgeKey = 'missing'
  const options = new URLSearchParams(location.search)
  // With `?no-instances` there is none.
  if (options.has('no-instances')) list = []
  const player: Account = { id: 'a', name: options.get('name') ?? 'Ejemplo', verified_at: now - 3600, active: true }
  // With `?signed-out` the page starts without an account.
  let accounts: Account[] = options.has('signed-out') ? [] : [player]
  const signIn = async (ms: number) => {
    await new Promise((done) => setTimeout(done, ms))
    accounts = [player]
    return player
  }
  let settings: Settings = { game: {}, java: {}, concurrency: 16, on_play: 'keep', channel: 'release', share: { options: true, resource_packs: false, servers: true, commands: false, hotbars: false }, discord: false, notices: true, playtime: true, quick_install: false }
  const timers = new Map<string, ReturnType<typeof setInterval>>()

  const find = (id: unknown) => list.find((instance) => instance.id === id)
  function put(id: string, change: Partial<InstanceView>): void {
    list = list.map((one) => (one.id === id ? { ...one, ...change } : one))
    void emit('instance-update', find(id))
  }
  function install(id: string): void {
    let done = 0
    put(id, { activity: { type: 'installing', task: id } })
    timers.set(
      id,
      setInterval(() => {
        done += 4
        void emit('task-update', { task_id: id, state: { type: 'progress', done, total: 100 } })
        if (done < 100) return
        clearInterval(timers.get(id))
        put(id, { activity: null, installed: true })
      }, 150),
    )
  }
  const lines: Line[] = Array.from({ length: 400 }, (_, i) => ({
    level: i % 37 === 5 ? 'warn' : i % 91 === 7 ? 'error' : 'info',
    time: Date.now() - (400 - i) * 900,
    text: `[Render thread] Línea de ejemplo ${i + 1}`,
  }))

  let worlds: World[] = [
    { folder: 'Mundo nuevo', name: 'La aldea del bosque', mode: 'survival', version: '26.4.1', last_played: now - 5400 },
    { folder: 'Pruebas', name: 'Pruebas', mode: 'creative', version: '26.4', last_played: now - 400_000 },
    { folder: 'Una vida', name: 'Una vida', mode: 'hardcore', version: '26.4.1', last_played: now - 900_000 },
  ]
  let servers: Server[] = [
    { index: 0, name: 'Con amigos', address: 'amigos.example' },
    { index: 1, name: 'El antiguo', address: 'apagado.example' },
  ]

  const at = now - 86_400
  let files: Record<string, string | null> = {
    config: null,
    'config/sodium-options.json': '{\n  "quality": {\n    "weather_quality": "DEFAULT"\n  }\n}\n',
    'config/example.toml': '# Ejemplo\n[general]\nenabled = true\n',
    logs: null,
    'logs/latest.log': '[12:00:00] [main/INFO]: Ejemplo\n',
    mods: null,
    'options.txt': 'fov:0.0\nguiScale:3\nlang:es_es\n',
  }
  const within = (folder: string) => (path: string) =>
    path.slice(0, Math.max(0, path.lastIndexOf('/'))) === folder
  function picture(seed: number): string {
    const canvas = Object.assign(document.createElement('canvas'), { width: 640, height: 360 })
    const draw = canvas.getContext('2d')
    if (!draw) return ''
    const sky = draw.createLinearGradient(0, 0, 0, 360)
    sky.addColorStop(0, `hsl(${200 + seed * 40} 60% 45%)`)
    sky.addColorStop(1, `hsl(${20 + seed * 30} 70% 70%)`)
    draw.fillStyle = sky
    draw.fillRect(0, 0, 640, 360)
    draw.fillStyle = `hsl(${100 + seed * 12} 35% 28%)`
    for (let x = 0; x < 640; x += 40) draw.fillRect(x, 250 - Math.sin(x / 90 + seed) * 60, 40, 360)
    return canvas.toDataURL('image/png')
  }
  let shots: Screenshot[] = Array.from({ length: 7 }, (_, i) => ({
    instance: list[i % 2]?.id ?? '',
    name: `${i}.png`,
    size: 900_000,
    modified: now - i * 40_000,
  }))

  type Values = Record<string, unknown>
  const answers: Record<string, (values: Values) => unknown> = {
    app_info: () => ({ name: 'Basalt', version: '0.0.0', repository: '', memory_mb: 32_768, discord: true, updates: true }),
    instances: () => list,
    create_instance: ({ new: created }) => {
      const id = `nueva-${list.length}`
      list = [...list, make(id, '', { ...(created as object), installed: false, created_at: now })]
      return find(id)
    },
    create_pack: ({ name, icon }) => {
      const id = `pack-${list.length}`
      const pack = { title: 'Valle Escondido', number: '2.4.0', project: 'p9', version: 'p9-39', channel: 'release' } as const
      list = [...list, make(id, name as string, { icon: icon as string | null, pack, installed: false, created_at: now })]
      install(id)
      return find(id)
    },
    import_instance: ({ id: from }) => {
      const id = `otra-${list.length}`
      list = [...list, make(id, `Importada ${from as string}`, { installed: false, created_at: now })]
      install(id)
      return find(id)
    },
    unlink_pack: ({ id }) => {
      put(id as string, { pack: null })
      return find(id)
    },
    edit_instance: ({ id, edit }) => put(id as string, edit as Partial<InstanceView>),
    duplicate_instance: ({ id, name }) => {
      const copy = { ...(find(id) as InstanceView), id: `copia-${list.length}`, name: name as string }
      list = [...list, copy]
      void emit('instance-update', copy)
      return copy
    },
    delete_instance: ({ id }) => {
      list = list.filter((one) => one.id !== id)
      void emit('instance-removed', id)
    },
    install_instance: ({ id }) => install(id as string),
    play_instance: ({ id }) =>
      put(id as string, {
        activity: { type: 'running', since: now, offline: false, rosetta: false },
        last_played: Math.floor(Date.now() / 1000),
        crash: null,
      }),
    stop_instance: ({ id }) => {
      clearInterval(timers.get(id as string))
      put(id as string, { activity: null })
    },
    world_list: () => ({ list: worlds, direct: true }),
    backups: () => [
      { file: 'Mundo nuevo (2).zip', size: 48_000_000, modified: now - 90_000 },
      { file: 'Mundo nuevo (1).zip', size: 45_500_000, modified: now - 700_000 },
    ],
    restore_backup: () => {
      const [world] = worlds
      if (world) worlds = [...worlds, { ...world, folder: 'Mundo nuevo (2)', name: 'La aldea del bosque (2)' }]
      return 'Mundo nuevo (2)'
    },
    recent_places: () => [
      ...worlds.slice(0, 2).map((world) => ({
        instance: list[0]?.id,
        target: { type: 'world', folder: world.folder },
        name: world.name,
        icon: null,
        played: world.last_played,
      })),
      { instance: list[1]?.id, target: { type: 'server', address: 'amigos.example' }, name: 'Con amigos', icon: null, played: now - 500_000 },
    ],
    back_up_world: ({ folder }) => `${folder as string} (1).zip`,
    delete_world: ({ folder }) => void (worlds = worlds.filter((world) => world.folder !== folder)),
    list_files: ({ path }) =>
      Object.entries(files)
        .filter(([file]) => within(path as string)(file))
        .map(([file, text]) => ({
          name: file.split('/').at(-1),
          folder: text === null,
          size: text?.length ?? 0,
          modified: at,
        })),
    read_file: ({ path }) => ({ text: files[path as string] ?? '', editable: !(path as string).endsWith('.log') }),
    save_file: ({ path, text }) => void (files[path as string] = text as string),
    bring_files: ({ folder, files: all }) => {
      for (const path of all as string[]) files[[folder, path.split(/[\\/]/).at(-1)].filter(Boolean).join('/')] = ''
    },
    create_file: ({ path, folder }) => void (files[path as string] = folder ? null : ''),
    rename_file: ({ path, name }) => {
      const to = [...(path as string).split('/').slice(0, -1), name].join('/')
      files = Object.fromEntries(Object.entries(files).map(([file, text]) => [file === path ? to : file, text]))
    },
    delete_file: ({ path }) => {
      files = Object.fromEntries(Object.entries(files).filter(([file]) => file !== path))
      shots = shots.filter((shot) => `screenshots/${shot.name}` !== path)
    },
    read_picture: ({ path }) => picture(Number.parseInt((path as string).split('/').at(-1) ?? '0')),
    screenshots: ({ id }) => shots.filter((shot) => id === null || shot.instance === id),
    servers: () => servers,
    save_server: ({ place, name, address }) => {
      const index = (place as { index: number } | null)?.index ?? servers.length
      servers[index] = { index, name: (name || address) as string, address: address as string }
      return [...servers]
    },
    remove_server: ({ place }) =>
      (servers = servers
        .filter(({ index }) => index !== (place as { index: number }).index)
        .map((server, index) => ({ ...server, index }))),
    server_status: ({ address }) =>
      address === 'apagado.example'
        ? Promise.reject(new Error('offline'))
        : { motd: 'Bienvenido al servidor de ejemplo', version: 'Paper 26.4.1', online: 1204, max: 5000, ping_ms: 38 },
    game_versions: () => [
      { id: '26.5-snapshot-2', kind: 'snapshot', release_time: '' },
      ...['26.4.1', '26.4', '26.3', '26.2', '26.1', '1.21.11', '1.20.1', '1.12.2', '1.8.9'].map((id) => ({
        id,
        kind: 'release',
        release_time: '',
      })),
    ],
    loader_games: () => ['26.4.1', '26.4', '26.3', '1.21.11', '1.20.1', '1.12.2'],
    loader_versions: () =>
      Array.from({ length: 60 }, (_, i) => ({
        version: `0.20.${60 - i}`,
        channel: i % 7 === 0 ? 'beta' : 'stable',
        recommended: i === 1,
        latest: i === 0,
        unavailable: i === 50 ? 'no_installer' : null,
      })),
    console: ({ from }) => ({
      lines: (from as number) ? [] : lines,
      next: 1,
      skipped: false,
    }),
    logs: () => [{ kind: 'log', name: 'latest.log', modified: now - 5400, size: 4000 }],
    read_log: () => lines.slice(0, 40),
    share_log: () => ({ id: 'Ejemplo', url: 'https://mclo.gs/Ejemplo' }),
    unshare_log: () => undefined,
    create_shortcut: ({ name }) => `${name as string}.lnk`,
    find_update: () => ({ version: '0.2.0', notes: null }),
    install_update: () => new Promise((resolve) => setTimeout(resolve, 1500)),
    tell: () => undefined,
    settings: () => settings,
    save_settings: ({ settings: next }) => void (settings = next as Settings),
    detect_java: () => [{ path: 'C:\\Java\\25\\bin\\java.exe', version: '25.0.1', major: 25, arch: 'amd64' }],
    check_java: ({ path }) => ({ path, version: '25.0.1', major: 25, arch: 'amd64' }),
    storage: () => ({
      instances: 2.1e9,
      game_files: 7.4e8,
      cache: 3.2e7,
      unused: 4.1e8,
      java: [{ id: 'mojang/java-runtime-epsilon/25.0.1', size: 2.4e8 }],
    }),
    data_folder: () => ({ path: 'C:\\Users\\Alex\\AppData\\Local\\Basalt', usual: true, left: null }),
    missing_data_folder: () => null,
    clear_unused: () => null,
    plan_move: () => ({ path: 'D:\\Juegos\\Basalt', size: 3.2e9, task: 'move' }),
    save_diagnosis: () => true,
    curseforge_key: () => curseforgeKey,
    set_curseforge_key: ({ key }) => (curseforgeKey = key ? 'saved' : 'missing'),
    accounts: () => accounts,
    account_face: () => FACE,
    use_account: () => undefined,
    cancel_sign_in: () => undefined,
    sign_in: () => signIn(900),
    start_device_sign_in: () => ({ code: 'ABCD1234', address: 'https://microsoft.com/link' }),
    finish_device_sign_in: () => signIn(4000),
    open_place: () => undefined,
    ...contentAnswers,
    ...serverAnswers(),
    ...skinAnswers(),
    remove_account: ({ id }) => void (accounts = accounts.filter((account) => account.id !== id)),
  }
  mockIPC(
    (command, values) => {
      const answer = answers[command]
      if (answer) return answer((values ?? {}) as Values) ?? null
      const error = { code: 'internal', message: `no example for ${command}`, retryable: false }
      return Promise.reject(error)
    },
    { shouldMockEvents: true },
  )
}
