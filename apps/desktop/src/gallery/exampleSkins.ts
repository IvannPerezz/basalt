import type { Look, NewLook, SavedSkin, SkinDetails, SkinFile, WornSkin } from '../ipc/bindings'

/** Drawn here: not the skin of anybody. */
function texture(skin: string, shirt: string, legs: string, hair: string, hat: boolean): string {
  const canvas = Object.assign(document.createElement('canvas'), { width: 64, height: 64 })
  const draw = canvas.getContext('2d')
  if (!draw) return ''
  const fill = (color: string, x: number, y: number, width: number, height: number) => {
    draw.fillStyle = color
    draw.fillRect(x, y, width, height)
  }
  fill(skin, 0, 8, 32, 8)
  fill(skin, 16, 0, 8, 8)
  fill(hair, 8, 0, 8, 8)
  fill(hair, 0, 8, 32, 2)
  fill(hair, 24, 8, 8, 6)
  fill('#fff', 9, 12, 6, 1)
  fill('#2b3a8f', 10, 12, 1, 1)
  fill('#2b3a8f', 13, 12, 1, 1)
  fill(shirt, 16, 16, 24, 16)
  fill(legs, 0, 16, 16, 16)
  fill(legs, 16, 48, 16, 16)
  for (const [x, y] of [[40, 16], [32, 48]] as const) {
    fill(skin, x, y, 16, 16)
    fill(shirt, x, y, 16, 9)
  }
  fill('#3a3a3a', 0, 29, 16, 3)
  fill('#3a3a3a', 16, 61, 16, 3)
  if (hat) {
    fill(shirt, 40, 0, 8, 8)
    fill(shirt, 32, 8, 32, 3)
  }
  return canvas.toDataURL('image/png')
}
function cape(color: string, mark: string): string {
  const canvas = Object.assign(document.createElement('canvas'), { width: 64, height: 32 })
  const draw = canvas.getContext('2d')
  if (!draw) return ''
  draw.fillStyle = color
  draw.fillRect(0, 0, 22, 17)
  draw.fillStyle = mark
  draw.fillRect(4, 5, 4, 7)
  return canvas.toDataURL('image/png')
}

export function skinAnswers(): Record<string, (values: Record<string, unknown>) => unknown> {
  let saved: SavedSkin[] = [
    { id: 3, name: 'Exploradora', variant: 'slim', group: 'Survival', texture: texture('#c68a5e', '#2f8f6b', '#3b4a63', '#5a2d18', true) },
    { id: 2, name: 'Minero', variant: 'classic', group: 'Survival', texture: texture('#e0ac86', '#b5562b', '#4a4038', '#2a2320', false) },
    { id: 1, name: 'Noche', variant: 'classic', texture: texture('#8a5a3c', '#3c3570', '#1f1d33', '#111', true) },
  ]
  // `?skin=` has the address of another one, to see how it looks.
  const own = new URLSearchParams(location.search).get('skin')
  let look: Look = {
    skin: own ?? texture('#d8a47c', '#c9403a', '#2d4d7a', '#d9b04a', false),
    variant: 'classic',
    capes: [
      { id: 'c1', name: 'Migrator', active: true, texture: cape('#8f2d2d', '#e8c04a') },
      { id: 'c2', name: 'Vanilla', active: false, texture: cape('#2d6b3a', '#d8e8d0') },
    ],
  }
  const now = Math.floor(Date.now() / 1000)
  const remember = () => ({ texture: look.skin ?? '', variant: look.variant, at: Math.floor(Date.now() / 1000) })
  let worn: WornSkin[] = [remember(), ...saved.slice(0, 2).map(({ texture, variant }, i) => ({ texture, variant, at: now - 86400 * (i + 1) }))]
  const wait = () => new Promise((resolve) => setTimeout(resolve, 400))
  const game: SkinFile[] = ['Alex', 'Ari', 'Steve'].map((name, i) => ({
    name,
    variant: name === 'Alex' ? 'slim' : 'classic',
    texture: texture('#d8a47c', ['#5f8f3a', '#8f3a6b', '#2f8f9f'][i] ?? '', '#3b3f63', '#5a3a1d', false),
  }))
  return {
    game_skins: () => game,
    // Plain colors with a border: the ones of the game are not ours.
    game_textures: async ({ names }) => {
      await wait()
      return (names as string[]).map((name, i) => {
        const canvas = Object.assign(document.createElement('canvas'), { width: 64, height: 64 })
        const draw = canvas.getContext('2d')
        if (draw) {
          draw.fillStyle = `hsl(${i * 47} 45% 35%)`
          draw.fillRect(0, 0, 64, 64)
          draw.fillStyle = `hsl(${i * 47} 50% 55%)`
          draw.fillRect(6, 6, 52, 52)
        }
        return { name, picture: canvas.toDataURL('image/png') }
      })
    },
    player_skin: async ({ name }) => {
      await wait()
      return { ...game[0], name }
    },
    skins: () => saved,
    read_skin: () => ({ name: 'nueva', variant: 'slim', texture: texture('#f0c8a0', '#d070a0', '#503050', '#803020', true) }),
    add_skin: ({ details, texture }) => (saved = [{ ...(details as SkinDetails), texture: texture as string, id: Date.now() }, ...saved]),
    edit_skin: ({ id, details }) =>
      (saved = saved.map((one) => (one.id === id ? { ...one, ...(details as SkinDetails) } : one))),
    remove_skin: ({ id }) => (saved = saved.filter((one) => one.id !== id)),
    worn_skins: () => worn,
    account_skin: () => (look.skin ? { name: '', texture: look.skin, variant: look.variant } : null),
    account_look: async ({ change }) => {
      await wait()
      const wanted = change as NewLook | null
      if (wanted?.type === 'skin') look = { ...look, skin: wanted.texture, variant: wanted.variant }
      if (wanted?.type === 'cape') look = { ...look, capes: look.capes.map((one) => ({ ...one, active: one.id === wanted.id })) }
      worn = [remember(), ...worn.filter(({ texture }) => texture !== look.skin)]
      return look
    },
  }
}
