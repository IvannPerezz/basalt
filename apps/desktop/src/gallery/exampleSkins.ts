import type { Look, NewLook, SavedSkin, SkinFile } from '../ipc/bindings'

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
    { id: 3, name: 'Exploradora', variant: 'slim', texture: texture('#c68a5e', '#2f8f6b', '#3b4a63', '#5a2d18', true) },
    { id: 2, name: 'Minero', variant: 'classic', texture: texture('#e0ac86', '#b5562b', '#4a4038', '#2a2320', false) },
    { id: 1, name: 'Noche', variant: 'classic', texture: texture('#8a5a3c', '#3c3570', '#1f1d33', '#111', true) },
  ]
  let look: Look = {
    skin: texture('#d8a47c', '#c9403a', '#2d4d7a', '#d9b04a', false),
    variant: 'classic',
    capes: [
      { id: 'c1', name: 'Migrator', active: true, texture: cape('#8f2d2d', '#e8c04a') },
      { id: 'c2', name: 'Vanilla', active: false, texture: cape('#2d6b3a', '#d8e8d0') },
    ],
  }
  const wait = () => new Promise((resolve) => setTimeout(resolve, 400))
  const game: SkinFile[] = ['Alex', 'Ari', 'Steve'].flatMap((name, i) =>
    (['classic', 'slim'] as const).map((variant) => ({
      name,
      variant,
      texture: texture('#d8a47c', ['#5f8f3a', '#8f3a6b', '#2f8f9f'][i] ?? '', '#3b3f63', '#5a3a1d', false),
    })),
  )
  return {
    game_skins: () => game,
    player_skin: async ({ name }) => {
      await wait()
      return { ...game[0], name }
    },
    skins: () => saved,
    read_skin: () => ({ name: 'nueva', variant: 'slim', texture: texture('#f0c8a0', '#d070a0', '#503050', '#803020', true) }),
    add_skin: (values) => (saved = [{ ...(values as Omit<SavedSkin, 'id'>), id: Date.now() }, ...saved]),
    edit_skin: ({ id, name, variant }) =>
      (saved = saved.map((one) => (one.id === id ? { ...one, name: name as string, variant: variant as 'slim' } : one))),
    remove_skin: ({ id }) => (saved = saved.filter((one) => one.id !== id)),
    account_look: async ({ change }) => {
      await wait()
      const wanted = change as NewLook | null
      if (wanted?.type === 'skin') look = { ...look, skin: wanted.texture, variant: wanted.variant }
      if (wanted?.type === 'cape') look = { ...look, capes: look.capes.map((one) => ({ ...one, active: one.id === wanted.id })) }
      return look
    },
  }
}
