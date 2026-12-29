import { afterEach, expect, it } from 'vitest'

import { setMotionFeel, springs } from './tokens'

afterEach(() => setMotionFeel('soft'))

it('the firm design never bounces, and going back restores the soft one', () => {
  setMotionFeel('firm')
  expect(Object.values(springs).every(({ damping }) => damping === 1)).toBe(true)
  setMotionFeel('soft')
  expect(springs.bouncy).toEqual({ damping: 0.62, response: 0.42 })
})
