import { expect, test } from 'vitest'

import { append, filterRows, LIMIT, toRows, type Row } from './logs'

const rows = toRows([
  { level: 'info', time: 5, text: 'Loading Minecraft' },
  { level: 'error', time: 6, text: 'java.lang.Error\n\tat a.B' },
])

test('a text with several lines takes several rows, and only the first has the time', () => {
  expect(rows).toEqual([
    { level: 'info', time: 5, text: 'Loading Minecraft' },
    { level: 'error', time: 6, text: 'java.lang.Error' },
    { level: 'error', time: null, text: '    at a.B' },
  ])
})

test('rows are filtered by level and text', () => {
  expect(filterRows(rows, new Set(['error'] as const), '')).toHaveLength(2)
  expect(filterRows(rows, new Set(['error', 'warn', 'info', 'debug'] as const), 'MINE')).toHaveLength(1)
})

test('the oldest rows are dropped at the limit', () => {
  const many: Row[] = Array.from({ length: LIMIT }, () => ({ level: 'info', time: null, text: '' }))
  const all = append(many, rows)
  expect(all).toHaveLength(LIMIT)
  expect(all.at(-1)?.text).toBe('    at a.B')
})
