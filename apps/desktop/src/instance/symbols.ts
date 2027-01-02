/** What can be drawn in an icon. The pictures are read from the installed game: they are not ours to distribute. */

type Size = readonly [x: number, y: number, z: number]
export interface Layer {
  texture: string
  /** Part of the texture, in the pixels of the original one. By default, a whole square. */
  part?: readonly [x: number, y: number, width: number, height: number]
  tint?: string
  /** Width that the numbers of `part` are for, when the texture can have more detail. */
  across?: number
  /** The textures of chests are upside down. */
  turned?: boolean
}
/** `y` goes down, and `z` goes away from the front, which is the face on the left. */
export interface Box {
  at: Size
  size: Size
  top: readonly Layer[]
  front: readonly Layer[]
  side: readonly Layer[]
}
export type Group = 'blocks' | 'items' | 'mobs'
export interface Symbol {
  id: string
  group: Group
  /** From the one at the back to the one in front. */
  boxes: readonly Box[]
  /** The items are seen from the front, like in the game. */
  flat?: string
}

const GRASS = '#91bd59'
const LEAVES = '#77ab2f'

const square = (texture: string, tint?: string): Layer[] => [{ texture: `block/${texture}`, ...(tint && { tint }) }]

/** A whole block. What is not said is like its front. */
function block(id: string, front = id, top = front, side = front, tint?: string): Symbol {
  const box: Box = {
    at: [0, 0, 0],
    size: [16, 16, 16],
    top: square(top, tint),
    front: square(front, tint),
    side: square(side, tint),
  }
  return { id, group: 'blocks', boxes: [box] }
}

/** A block that is lower than the others, or narrower. */
function low(height: number, margin: number, front: string, top: string, side = front): Box {
  const width = 16 - margin * 2
  const face = (texture: string): Layer[] => [
    { texture: `block/${texture}`, part: [margin, 16 - height, width, height] },
  ]
  return {
    at: [margin, 16 - height, margin],
    size: [width, height, width],
    top: [{ texture: `block/${top}`, part: [margin, margin, width, width] }],
    front: face(front),
    side: face(side),
  }
}
const lower = (id: string, ...boxes: Box[]): Symbol => ({ id, group: 'blocks', boxes })

const item = (id: string, texture = id): Symbol => ({ id, group: 'items', boxes: [], flat: `item/${texture}` })

/** A box of a creature, whose faces are unfolded from one point of the texture. */
function part(texture: string, [u, v]: readonly [number, number], size: Size, at: Size = [0, 0, 0], grow = 0, across?: number): Box {
  const [w, h, d] = size
  const face = (x: number, y: number, width: number, height: number): Layer[] => [
    { texture: `entity/${texture}`, part: [u + x, v + y, width, height], ...(across && { across }) },
  ]
  return {
    at: [at[0] - grow, at[1] - grow, at[2] - grow],
    size: [w + grow * 2, h + grow * 2, d + grow * 2],
    top: face(d, 0, w, d),
    front: face(d, d, w, h),
    side: face(d + w, d, d, h),
  }
}
/** Only what goes out of another box. */
function cut(box: Box, depth: number): Box {
  const change = (layers: readonly Layer[], top: boolean): Layer[] =>
    layers.map(({ part: [x, y, w, h] = [0, 0, 0, 0], ...layer }) => ({
      ...layer,
      part: top ? [x, y + h - depth, w, depth] : [x, y, depth, h],
    }))
  const [w, h] = box.size
  return { ...box, size: [w, h, depth], top: change(box.top, true), side: change(box.side, false) }
}
const mob = (id: string, ...boxes: Box[]): Symbol => ({ id, group: 'mobs', boxes })
const CUBE: Size = [8, 8, 8]

function chest(id: string, texture: string): Symbol {
  const box = (v: number, size: Size, at: Size): Box => {
    const [w, h, d] = size
    const face = (x: number, y: number, width: number, height: number): Layer[] => [
      { texture: `entity/chest/${texture}`, part: [x, v + y, width, height], turned: true },
    ]
    return { at, size, top: face(d + w, 0, w, d), front: face(d * 2 + w, d, w, h), side: face(d + w, d, d, h) }
  }
  return {
    id,
    group: 'blocks',
    boxes: [box(19, [14, 10, 14], [0, 4, 0]), box(0, [14, 5, 14], [0, 0, 0]), box(0, [2, 4, 1], [6, 3, -1])],
  }
}

const grass = block('grass_block', 'grass_block_side', 'grass_block_top')
const [grassBox] = grass.boxes as [Box]
const grassSide = [...square('grass_block_side'), ...square('grass_block_side_overlay', GRASS)]

const inside = (texture: string, margin: number): Box => {
  const size = 16 - margin * 2
  const face: Layer[] = [{ texture: `block/${texture}`, part: [margin, margin, size, size] }]
  return { at: [margin, margin, margin], size: [size, size, size], top: face, front: face, side: face }
}

export const symbols: readonly Symbol[] = [
  { ...grass, boxes: [{ ...grassBox, top: square('grass_block_top', GRASS), front: grassSide, side: grassSide }] },
  block('dirt'),
  block('stone'),
  block('cobblestone'),
  block('deepslate', 'deepslate', 'deepslate_top'),
  block('basalt', 'basalt_side', 'basalt_top'),
  block('bedrock'),
  block('sand'),
  block('oak_log', 'oak_log', 'oak_log_top'),
  block('oak_planks'),
  block('oak_leaves', 'oak_leaves', 'oak_leaves', 'oak_leaves', LEAVES),
  block('birch_log', 'birch_log', 'birch_log_top'),
  block('cherry_log', 'cherry_log', 'cherry_log_top'),
  block('cherry_leaves'),
  block('mycelium', 'mycelium_side', 'mycelium_top'),
  block('snow_block', 'snow'),
  block('ice'),
  block('crafting_table', 'crafting_table_front', 'crafting_table_top', 'crafting_table_side'),
  block('furnace', 'furnace_front_on', 'furnace_top', 'furnace_side'),
  block('blast_furnace', 'blast_furnace_front_on', 'blast_furnace_top', 'blast_furnace_side'),
  block('smithing_table', 'smithing_table_front', 'smithing_table_top', 'smithing_table_side'),
  block('crafter', 'crafter_south', 'crafter_top', 'crafter_east'),
  chest('chest', 'normal'),
  chest('ender_chest', 'ender'),
  block('barrel', 'barrel_side', 'barrel_top'),
  block('bookshelf', 'bookshelf', 'oak_planks'),
  lower('enchanting_table', low(12, 0, 'enchanting_table_side', 'enchanting_table_top')),
  lower('beacon', low(3, 2, 'obsidian', 'obsidian'), low(14, 3, 'beacon', 'beacon'), ...block('glass').boxes),
  block('tnt', 'tnt_side', 'tnt_top'),
  block('jukebox', 'jukebox_side', 'jukebox_top'),
  block('note_block'),
  block('command_block', 'command_block_side', 'command_block_front'),
  block('spawner'),
  block('bee_nest', 'bee_nest_front_honey', 'bee_nest_top', 'bee_nest_side'),
  block('piston', 'piston_side', 'piston_top'),
  block('sticky_piston', 'piston_side', 'piston_top_sticky'),
  block('observer', 'observer_front', 'observer_top', 'observer_side'),
  block('dispenser', 'dispenser_front', 'furnace_top', 'furnace_side'),
  block('redstone_lamp', 'redstone_lamp_on'),
  block('target', 'target_side', 'target_top'),
  block('coal_ore'),
  block('iron_ore'),
  block('gold_ore'),
  block('redstone_ore'),
  block('lapis_ore'),
  block('emerald_ore'),
  block('diamond_ore'),
  block('ancient_debris', 'ancient_debris_side', 'ancient_debris_top'),
  block('copper_block'),
  block('iron_block'),
  block('gold_block'),
  block('redstone_block'),
  block('lapis_block'),
  block('emerald_block'),
  block('diamond_block'),
  block('netherite_block'),
  block('amethyst_block'),
  block('quartz_block', 'quartz_block_side', 'quartz_block_top'),
  block('obsidian'),
  block('crying_obsidian'),
  block('respawn_anchor', 'respawn_anchor_side4', 'respawn_anchor_top'),
  block('netherrack'),
  block('magma_block', 'magma'),
  block('glowstone'),
  block('crimson_nylium', 'crimson_nylium_side', 'crimson_nylium'),
  block('warped_nylium', 'warped_nylium_side', 'warped_nylium'),
  block('end_stone'),
  lower('end_portal_frame', low(13, 0, 'end_portal_frame_side', 'end_portal_frame_top')),
  block('purpur_block'),
  block('sculk'),
  block('sculk_catalyst', 'sculk_catalyst_side', 'sculk_catalyst_top'),
  block('sea_lantern'),
  block('sponge'),
  lower('slime_block', inside('slime_block', 3), ...block('slime_block').boxes),
  block('honey_block', 'honey_block_side', 'honey_block_top'),
  block('moss_block'),
  lower('cactus', { ...low(16, 1, 'cactus_side', 'cactus_top') }),
  block('hay_block', 'hay_block_side', 'hay_block_top'),
  block('melon', 'melon_side', 'melon_top'),
  block('carved_pumpkin', 'carved_pumpkin', 'pumpkin_top', 'pumpkin_side'),
  block('jack_o_lantern', 'jack_o_lantern', 'pumpkin_top', 'pumpkin_side'),
  lower('cake', low(8, 1, 'cake_side', 'cake_top')),

  item('wooden_pickaxe'),
  item('iron_pickaxe'),
  item('diamond_pickaxe'),
  item('netherite_pickaxe'),
  item('iron_sword'),
  item('diamond_sword'),
  item('netherite_sword'),
  item('diamond_axe'),
  item('golden_hoe'),
  item('bow'),
  item('crossbow', 'crossbow_standby'),
  item('trident'),
  item('mace'),
  item('fishing_rod'),
  item('shears'),
  item('iron_helmet'),
  item('diamond_chestplate'),
  item('elytra'),
  item('totem_of_undying'),
  item('nether_star'),
  item('end_crystal'),
  item('ender_pearl'),
  item('ender_eye'),
  item('diamond'),
  item('emerald'),
  item('iron_ingot'),
  item('gold_ingot'),
  item('netherite_ingot'),
  item('amethyst_shard'),
  item('redstone'),
  item('blaze_rod'),
  item('bone'),
  item('apple'),
  item('golden_apple'),
  item('bread'),
  item('cookie'),
  item('sweet_berries'),
  item('water_bucket'),
  item('lava_bucket'),
  item('milk_bucket'),
  item('enchanted_book'),
  item('writable_book'),
  item('map', 'filled_map'),
  item('spyglass'),
  item('experience_bottle'),
  item('firework_rocket'),
  item('snowball'),
  item('slime_ball'),
  item('campfire'),
  item('lantern'),
  item('soul_lantern'),
  item('bell'),
  item('saddle'),
  item('name_tag'),
  item('music_disc', 'music_disc_cat'),
  item('heart_of_the_sea'),

  mob('steve', part('player/wide/steve', [0, 0], CUBE), part('player/wide/steve', [32, 0], CUBE, [0, 0, 0], 0.5)),
  mob('alex', part('player/slim/alex', [0, 0], CUBE), part('player/slim/alex', [32, 0], CUBE, [0, 0, 0], 0.5)),
  mob('creeper', part('creeper/creeper', [0, 0], CUBE)),
  mob('zombie', part('zombie/zombie', [0, 0], CUBE)),
  mob('drowned', part('zombie/drowned', [0, 0], CUBE)),
  mob('skeleton', part('skeleton/skeleton', [0, 0], CUBE)),
  mob('wither_skeleton', part('skeleton/wither_skeleton', [0, 0], CUBE)),
  mob('spider', part('spider/spider', [32, 4], CUBE)),
  mob('enderman', part('enderman/enderman', [0, 0], CUBE), part('enderman/enderman_eyes', [0, 0], CUBE)),
  mob('blaze', part('blaze/blaze', [0, 0], CUBE)),
  mob('ghast', part('ghast/ghast', [0, 0], [16, 16, 16], [0, 0, 0], 0, 64)),
  mob('happy_ghast', part('ghast/happy_ghast', [0, 0], [16, 16, 16], [0, 0, 0], 0, 64)),
  mob(
    'piglin',
    part('piglin/piglin', [39, 6], [1, 5, 4], [-1, 2, 2]),
    part('piglin/piglin', [0, 0], [10, 8, 8]),
    part('piglin/piglin', [51, 6], [1, 5, 4], [10, 2, 2]),
    part('piglin/piglin', [31, 1], [4, 4, 1], [3, 4, -1]),
    part('piglin/piglin', [2, 0], [1, 2, 1], [2, 6, -1]),
    part('piglin/piglin', [2, 4], [1, 2, 1], [7, 6, -1]),
  ),
  mob(
    'slime',
    part('slime/slime', [0, 16], [6, 6, 6], [1, 1, 1]),
    part('slime/slime', [32, 0], [2, 2, 2], [0.75, 2, 0.5]),
    part('slime/slime', [32, 4], [2, 2, 2], [5.25, 2, 0.5]),
    part('slime/slime', [32, 8], [1, 1, 1], [4, 5, 0.5]),
    part('slime/slime', [0, 0], CUBE),
  ),
  mob('wither', part('wither/wither', [0, 0], CUBE)),
  mob(
    'warden',
    part('warden/warden', [52, 32], [16, 16, 0], [-16, -9, 5]),
    part('warden/warden', [0, 32], [16, 16, 10]),
    part('warden/warden', [58, 0], [16, 16, 0], [16, -9, 5]),
  ),
  mob(
    'ender_dragon',
    part('enderdragon/dragon', [112, 30], [16, 16, 16], [0, 0, 16]),
    part('enderdragon/dragon', [0, 0], [2, 4, 6], [3, -4, 22]),
    part('enderdragon/dragon', [0, 0], [2, 4, 6], [11, -4, 22]),
    part('enderdragon/dragon', [176, 65], [12, 4, 16], [2, 12, 0]),
    part('enderdragon/dragon', [176, 44], [12, 5, 16], [2, 7, 0]),
    part('enderdragon/dragon', [112, 0], [2, 2, 4], [3, 5, 2]),
    part('enderdragon/dragon', [112, 0], [2, 2, 4], [11, 5, 2]),
  ),
  mob('shulker', part('shulker/shulker', [0, 28], [16, 8, 16], [0, 8, 0]), part('shulker/shulker', [0, 0], [16, 12, 16])),
  mob('villager', part('villager/villager', [0, 0], [8, 10, 8]), part('villager/villager', [24, 0], [2, 4, 2], [3, 7, -2])),
  mob('iron_golem', part('iron_golem/iron_golem', [0, 0], [8, 10, 8]), part('iron_golem/iron_golem', [24, 0], [2, 4, 2], [3, 7, -2])),
  mob('pig', part('pig/pig_temperate', [0, 0], CUBE), part('pig/pig_temperate', [16, 16], [4, 3, 1], [2, 4, -1])),
  mob(
    'cow',
    part('cow/cow_temperate', [22, 0], [1, 3, 1], [-1, -1, 1]),
    part('cow/cow_temperate', [0, 0], [8, 8, 6]),
    part('cow/cow_temperate', [22, 0], [1, 3, 1], [8, -1, 1]),
    part('cow/cow_temperate', [1, 33], [6, 3, 1], [1, 5, -1]),
  ),
  mob(
    'sheep',
    part('sheep/sheep_wool', [0, 0], [6, 6, 6], [0, 0, 2], 0.6),
    cut(part('sheep/sheep', [0, 0], [6, 6, 8]), 2),
  ),
  mob(
    'chicken',
    part('chicken/chicken_temperate', [0, 0], [4, 6, 3]),
    cut(part('chicken/chicken_temperate', [14, 4], [2, 2, 2], [1, 4, -1]), 1),
    part('chicken/chicken_temperate', [14, 0], [4, 2, 2], [0, 2, -2]),
  ),
  mob(
    'bee',
    part('bee/bee', [0, 0], [7, 7, 10]),
    part('bee/bee', [2, 3], [1, 2, 3], [1, 0, -3]),
    part('bee/bee', [2, 0], [1, 2, 3], [5, 0, -3]),
  ),
  mob(
    'fox',
    part('fox/fox', [1, 5], [8, 6, 6]),
    part('fox/fox', [8, 1], [2, 2, 1], [0, -2, 1]),
    part('fox/fox', [15, 1], [2, 2, 1], [6, -2, 1]),
    part('fox/fox', [6, 18], [4, 2, 3], [2, 4, -3]),
  ),
  mob(
    'wolf',
    part('wolf/wolf', [0, 0], [6, 6, 4]),
    part('wolf/wolf', [16, 14], [2, 2, 1], [0, -2, 2]),
    part('wolf/wolf', [16, 14], [2, 2, 1], [4, -2, 2]),
    part('wolf/wolf', [0, 10], [3, 3, 4], [1.5, 3, -4]),
  ),
  mob(
    'panda',
    part('panda/panda', [0, 6], [13, 10, 9]),
    part('panda/panda', [52, 25], [5, 3, 1], [-2, -3, 3]),
    part('panda/panda', [52, 25], [5, 3, 1], [10, -3, 3]),
    part('panda/panda', [45, 16], [7, 5, 2], [3, 5, -2]),
  ),
  mob(
    'axolotl',
    part('axolotl/axolotl_lucy', [0, 40], [3, 7, 0], [-3, -2, 4]),
    part('axolotl/axolotl_lucy', [0, 1], [8, 5, 5]),
    part('axolotl/axolotl_lucy', [3, 37], [8, 3, 0], [0, -3, 4]),
    part('axolotl/axolotl_lucy', [11, 40], [3, 7, 0], [8, -2, 4]),
  ),
  mob('allay', part('allay/allay', [0, 0], [5, 5, 5])),
]

/** The textures that a drawing needs. */
export function texturesOf({ boxes, flat }: Symbol): string[] {
  const layers = boxes.flatMap((box) => [...box.top, ...box.front, ...box.side])
  return [...new Set([...(flat ? [flat] : []), ...layers.map((layer) => layer.texture)])]
}
