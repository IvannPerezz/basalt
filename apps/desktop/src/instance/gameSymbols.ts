import { ref, shallowRef } from 'vue'

import { commands } from '../ipc/bindings'
import type { Textures } from './isometric'
import { pictureOf } from './recipe'
import { symbols, texturesOf, type Symbol } from './symbols'

export interface Drawing {
  symbol: Symbol
  picture: string
}

const textures = shallowRef<Textures>(new Map())
/** Only those of the installed game: old versions do not have them all. */
const drawings = shallowRef<Drawing[]>([])
const loading = ref(false)
const pause = () => new Promise((resolve) => setTimeout(resolve))

async function load(download: boolean): Promise<void> {
  if (loading.value || drawings.value.length) return
  loading.value = true
  try {
    const found = await commands.gameTextures([...new Set(symbols.flatMap(texturesOf))], download)
    const pictures = await Promise.all(
      found.map(async ({ name, picture }) => {
        const image = new Image()
        image.src = picture
        await image.decode()
        return [name, image] as const
      }),
    )
    const all = new Map(pictures)
    const ready: Drawing[] = []
    for (const symbol of symbols) {
      if (!texturesOf(symbol).every((name) => all.has(name))) continue
      ready.push({ symbol, picture: pictureOf(symbol, all) })
      // The window keeps answering meanwhile.
      if (ready.length % 12 === 0) await pause()
    }
    textures.value = all
    drawings.value = ready
  } finally {
    loading.value = false
  }
}

/** The drawings of the game. They are made once, the first time that they are needed. */
export const useGameSymbols = () => ({ textures, drawings, loading, load })
