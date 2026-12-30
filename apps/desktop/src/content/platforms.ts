import {
  Anvil,
  Boxes,
  Cable,
  Cat,
  Droplet,
  Droplets,
  Eye,
  Hexagon,
  LayoutGrid,
  Leaf,
  PaintBucket,
  Puzzle,
  Scroll,
  Send,
  Sun,
  Waves,
  Wind,
} from '@lucide/vue'
import type { Component } from 'vue'

import { loaderNames } from '../instance/loaders'
import { softwareNames } from '../servers/software'

/** `hue` is an angle: `LoaderPill.vue` chooses a tone of it that can be read in each theme. */
export interface Platform {
  name: string
  icon: Component
  hue?: number
}

const looks: Record<string, [Component, number]> = {
  fabric: [Scroll, 75],
  forge: [Anvil, 275],
  neoforge: [Cat, 50],
  quilt: [LayoutGrid, 315],
  bukkit: [PaintBucket, 60],
  bungeecord: [Cable, 95],
  folia: [Leaf, 140],
  paper: [Send, 20],
  purpur: [Hexagon, 300],
  spigot: [Droplet, 85],
  sponge: [Boxes, 100],
  velocity: [Wind, 220],
  waterfall: [Droplets, 255],
  iris: [Eye, 200],
  optifine: [Sun, 30],
}
const names: Record<string, string> = { ...loaderNames, ...softwareNames, iris: 'Iris', optifine: 'OptiFine' }
/** What these say is the kind of the project, not where it works. */
const KINDS = ['minecraft', 'datapack', 'mrpack']

export function platformsOf(loaders: readonly string[]): Platform[] {
  return loaders
    .filter((loader) => !KINDS.includes(loader))
    .map((loader) => {
      const [icon, hue] = looks[loader] ?? [loader === 'canvas' ? Waves : Puzzle]
      return {
        name: names[loader] ?? loader.charAt(0).toUpperCase() + loader.slice(1),
        icon,
        ...(hue !== undefined && { hue }),
      }
    })
    .sort((a, b) => a.name.localeCompare(b.name))
}
