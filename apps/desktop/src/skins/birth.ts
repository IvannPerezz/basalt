import { move, multiply, parts, sides, turnX, turnY, turnZ, type Matrix, type PartName, type Side } from './model'
import { numbers } from './stone'

/** How a player is born from its statue. Everything depends only on the seconds since it started. */

/** The statue trembles and cracks until here. Then the stone falls. */
export const CRACK_TIME = 1.2
const FALL_TIME = 1.5
/** When the player is free and has greeted. */
export const BIRTH_TIME = 4.5

type Keys = readonly (readonly [time: number, value: number])[]
/** Goes smoothly from each value to the next one. */
export function between(keys: Keys, time: number): number {
  const next = keys.findIndex(([at]) => at > time)
  const after = keys[next]
  const before = keys[next - 1]
  if (!after) return keys.at(-1)?.[1] ?? 0
  if (!before) return after[1]
  const part = (time - before[0]) / (after[0] - before[0])
  return before[1] + (after[1] - before[1]) * part * part * (3 - 2 * part)
}

/** How much stone has fallen, from 0 to 1. */
export const fallenAt = (time: number) => Math.min(1, Math.max(0, (time - CRACK_TIME) / FALL_TIME))

const TREMBLE: Keys = [[0, 0], [0.25, 0.06], [CRACK_TIME, 0.42], [1.9, 0.2], [2.3, 0]]
const JUMP: Keys = [[2.35, 0], [2.68, 2.8], [3, 0], [3.1, 0.4], [3.2, 0]]
const SPIN: Keys = [[2.3, 0], [3.05, Math.PI * 2]]
/** Asleep, the head hangs. Then it takes its first breath and looks around. */
const NOD: Keys = [[0, 0.42], [1.5, 0.46], [1.8, -0.5], [2.3, -0.35], [2.9, 0.18], [3.2, 0]]
const LOOK: Keys = [[1.65, 0], [1.82, 0.45], [2.02, -0.45], [2.2, 0.2], [2.35, 0]]
const PUSH: Keys = [[0, -0.22], [1.3, -0.22], [1.95, -0.7], [2.15, 0.25], [2.9, 0]]
const OPEN: Keys = [[1.9, 0], [2.15, 2.5], [2.6, 2.1], [3, 0.4], [3.2, 0]]
/** Only one arm says hello. */
const GREET: Keys = [[3.2, 0], [3.45, 2.75], [3.6, 2.3], [3.75, 2.75], [3.9, 2.3], [4.05, 2.7], [BIRTH_TIME, 0]]
const KICK: Keys = [[2.35, 0], [2.65, 0.6], [2.98, 0]]
const ALIVE: Keys = [[3.2, 0], [BIRTH_TIME, 1]]

/** How much it breathes. The stone does not. */
export const aliveAt = (time: number) => between(ALIVE, time)

export interface Place {
  x: number
  lift: number
  spin: number
}
export const placeAt = (time: number): Place => ({
  x: Math.sin(time * 73) * between(TREMBLE, time),
  lift: between(JUMP, time),
  // A whole turn ends where it started.
  spin: time >= 3.05 ? 0 : between(SPIN, time),
})

export function turnAt(part: PartName, time: number): Matrix {
  if (part === 'head') return multiply(turnY(between(LOOK, time)), turnX(between(NOD, time)))
  if (part === 'rightArm') return multiply(turnZ(-between(OPEN, time) - between(GREET, time)), turnX(between(PUSH, time)))
  if (part === 'leftArm') return multiply(turnZ(between(OPEN, time)), turnX(between(PUSH, time)))
  const kick = between(KICK, time)
  if (part === 'rightLeg') return multiply(turnZ(-kick * 0.4), turnX(-kick))
  if (part === 'leftLeg') return multiply(turnZ(kick * 0.4), turnX(kick * 0.8))
  if (part === 'cape') return turnX(kick * 1.6)
  return move(0, 0, 0)
}

export interface Chip {
  hot: boolean
  at: Matrix
}
interface Flight {
  born: number
  life: number
  size: number
  hot: boolean
  from: readonly [number, number, number]
  speed: readonly [number, number, number]
  turn: readonly [number, number]
  weight: number
}
const OUT: Record<Side, readonly [number, number, number]> = {
  front: [0, 0, 1],
  back: [0, 0, -1],
  right: [-1, 0, 0],
  left: [1, 0, 0],
  top: [0, 1, 0],
  bottom: [0, -1, 0],
}

/** One block for each piece of the surface, and sparks. */
function prepare(): Flight[] {
  const next = numbers(23)
  const spread = (size: number) => (next() - 0.5) * size
  const flights: Flight[] = []
  for (const { pivot, corner, size } of parts('classic')) {
    const middle = pivot.map((value, i) => value + (corner[i] ?? 0) + (size[i] ?? 0) / 2)
    for (const side of Object.keys(sides(0, 0, size)) as Side[]) {
      const out = OUT[side]
      const wide = size[out[0] ? 2 : 0] ?? 0
      const high = size[out[1] ? 2 : 1] ?? 0
      for (let a = 1; a < wide; a += 2) {
        for (let b = 1; b < high; b += 2) {
          const [p, q] = [a - wide / 2, b - high / 2]
          const offset = out[0] ? [0, q, p] : out[1] ? [p, 0, q] : [p, q, 0]
          const place = (i: 0 | 1 | 2) => (middle[i] ?? 0) + (offset[i] ?? 0) + (out[i] * (size[i] ?? 0)) / 2
          const from = [place(0), place(1), place(2)] as const
          const force = 9 + next() * 22
          flights.push({
            born: CRACK_TIME + FALL_TIME * ((1 - from[1] / 32) * 0.86 + next() * 0.1),
            life: 0.9 + next() * 0.7,
            size: 1 + next() * 1.3,
            hot: next() < 0.28,
            from,
            speed: [out[0] * force + spread(16), 7 + out[1] * force + next() * 16, out[2] * force + spread(16)],
            turn: [spread(18), spread(18)],
            weight: 52,
          })
        }
      }
    }
  }
  // Sparks go up, also before it breaks.
  for (let i = 0; i < 90; i++) {
    flights.push({
      born: 0.3 + next() * 2.4,
      life: 0.8 + next() * 0.9,
      size: 0.25 + next() * 0.45,
      hot: true,
      from: [spread(13), next() * 30, 3 + spread(8)],
      speed: [spread(14), 6 + next() * 12, spread(12)],
      turn: [spread(10), spread(10)],
      weight: -5,
    })
  }
  return flights
}
let flights: Flight[] | undefined

/** The pieces that are in the air. */
export function chipsAt(time: number): Chip[] {
  flights ??= prepare()
  return flights.flatMap(({ born, life, size, hot, from, speed, turn, weight }) => {
    const age = time - born
    if (age < 0 || age > life) return []
    // They get smaller at the end instead of disappearing.
    const scale = size * Math.min(1, (life - age) / (life * 0.4))
    const at = move(from[0] + speed[0] * age, from[1] + speed[1] * age - (weight * age * age) / 2, from[2] + speed[2] * age)
    const turned = multiply(turnX(turn[0] * age), turnY(turn[1] * age)).map((value, i) => (i < 12 ? value * scale : value))
    return [{ hot, at: multiply(at, turned) }]
  })
}
