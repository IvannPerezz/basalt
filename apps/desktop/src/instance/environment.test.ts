import { expect, test } from 'vitest'

import { formatVariables, parseVariables } from './environment'

test('a value can contain an equals sign, and empty lines are ignored', () => {
  const variables = parseVariables('A=1\n\n B = x=y \nALONE')
  expect(variables).toEqual([
    { name: 'A', value: '1' },
    { name: 'B', value: ' x=y' },
    { name: 'ALONE', value: '' },
  ])
  expect(formatVariables(variables.slice(0, 1))).toBe('A=1')
})
