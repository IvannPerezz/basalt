import { expect, test } from 'vitest'

import { heights, numbers } from './stone'

test('the head falls before the feet', () => {
  const all = heights()
  const at = (x: number, y: number) => all[y * 64 + x] ?? 0
  const [face, chest, foot] = [at(10, 10), at(22, 24), at(5, 30)]
  expect(face).toBeGreaterThan(chest)
  expect(chest).toBeGreaterThan(foot)
  expect(foot).toBeGreaterThan(0)
  expect(at(0, 0)).toBe(-1)
})

test('the numbers repeat', () => {
  const [a, b] = [numbers(7), numbers(7)]
  expect([a(), a(), a()]).toEqual([b(), b(), b()])
})
