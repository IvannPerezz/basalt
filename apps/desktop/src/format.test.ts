import { expect, test } from 'vitest'

import { formatAgo, formatBytes, formatDuration } from './format'

test('sizes use the unit that reads best', () => {
  expect(formatBytes(0, 'en')).toBe('0 byte')
  expect(formatBytes(1536, 'en')).toBe('2 kB')
  expect(formatBytes(1.5 * 1024 ** 3, 'en')).toBe('1.5 GB')
  expect(formatBytes(300 * 1024 ** 2, 'es')).toBe('300 MB')
})

test('played time has hours and minutes', () => {
  expect(formatDuration(59, 'en')).toBe('0 min')
  expect(formatDuration(3600, 'en')).toBe('1 hr')
  expect(formatDuration(3 * 3600 + 720, 'es')).toBe('3 h 12 min')
})

test('past moments are relative, and clocks that disagree do not show the future', () => {
  const now = 1_800_000_000
  expect(formatAgo(now - 86_400, now, 'en')).toBe('yesterday')
  expect(formatAgo(now - 7200, now, 'es')).toBe('hace 2 horas')
  expect(formatAgo(now + 500, now, 'en')).toBe('now')
})
