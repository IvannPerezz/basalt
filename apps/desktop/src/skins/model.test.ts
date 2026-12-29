import { expect, test } from 'vitest'

import { box, CAPE, front, move, multiply, parts, sides, STRIDE, turnY } from './model'

test('the face is where the game has it', () => {
  expect(sides(0, 0, [8, 8, 8]).front).toEqual({ x: 8, y: 8, width: 8, height: 8 })
  expect(sides(40, 16, [3, 12, 4]).back).toEqual({ x: 51, y: 20, width: 3, height: 12 })
})

test('every part stays inside its texture', () => {
  for (const variant of ['classic', 'slim'] as const) {
    for (const part of parts(variant)) {
      for (const layer of ['inner', 'outer'] as const) {
        const data = box(part, layer, [64, 64])
        expect(data).toHaveLength(6 * 6 * STRIDE)
        for (let i = 0; i < data.length; i += STRIDE) {
          expect(data[i + 3]).toBeGreaterThanOrEqual(0)
          expect(Math.max(data[i + 3] ?? 2, data[i + 4] ?? 2)).toBeLessThanOrEqual(1)
        }
      }
    }
  }
})

test('the limbs touch the body with both kinds of arms', () => {
  for (const variant of ['classic', 'slim'] as const) {
    const [right, left] = ['rightArm', 'leftArm'].map((name) => parts(variant).find((part) => part.name === name))
    expect((right?.pivot[0] ?? 0) + (right?.corner[0] ?? 0) + (right?.size[0] ?? 0)).toBe(-4)
    expect((left?.pivot[0] ?? 0) + (left?.corner[0] ?? 0)).toBe(4)
  }
})

test('the outside of the cape looks back', () => {
  const data = box(CAPE, 'inner', [64, 32])
  expect(data.slice(5, 8)).toEqual([-0, 0, -1])
  // It hangs behind its pivot.
  for (let i = 2; i < data.length; i += STRIDE) expect(data[i]).toBeLessThanOrEqual(0)
})

test('the front fits in 16×32', () => {
  for (const { from, x, y } of front('classic')) {
    expect(Math.min(x, y)).toBeGreaterThanOrEqual(0)
    expect(x + from.width).toBeLessThanOrEqual(16)
    expect(y + from.height).toBeLessThanOrEqual(32)
  }
})

test('matrices apply the last one first', () => {
  const matrix = multiply(move(10, 0, 0), turnY(Math.PI / 2))
  // A point in front ends at the right.
  const z = [matrix[8], matrix[9], matrix[10]].map((value, i) => (value ?? 0) + (matrix[12 + i] ?? 0))
  expect(z[0]).toBeCloseTo(11)
  expect(z[2]).toBeCloseTo(0)
})
