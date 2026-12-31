import { expect, test } from 'vitest'

import { between, BIRTH_TIME, chipsAt, CRACK_TIME, fallenAt, placeAt, turnAt } from './birth'
import { turnX } from './model'

test('values go from one key to the next', () => {
  const keys = [[1, 0], [2, 10]] as const
  expect([0, 1, 1.5, 2, 9].map((time) => between(keys, time))).toEqual([0, 0, 5, 10, 10])
})

test('the player ends as it always stands', () => {
  expect(fallenAt(BIRTH_TIME)).toBe(1)
  expect(placeAt(BIRTH_TIME).lift).toBe(0)
  expect(Math.abs(placeAt(BIRTH_TIME).x)).toBe(0)
  expect(placeAt(BIRTH_TIME).spin).toBe(0)
  for (const part of ['head', 'body', 'rightArm', 'leftArm', 'rightLeg', 'leftLeg', 'cape'] as const) {
    turnAt(part, BIRTH_TIME).forEach((value, i) => expect(value).toBeCloseTo(turnX(0)[i] ?? 0))
  }
  expect(chipsAt(BIRTH_TIME)).toEqual([])
})

test('blocks fly only once the stone breaks', () => {
  expect(chipsAt(0)).toEqual([])
  expect(chipsAt(CRACK_TIME - 0.1).every(({ hot }) => hot)).toBe(true)
  expect(chipsAt(CRACK_TIME + 0.8).length).toBeGreaterThan(80)
})
