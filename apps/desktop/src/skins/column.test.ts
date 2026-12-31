import { expect, test } from 'vitest'

import { COLUMN_VERTICES, columnShape } from './column'
import { STRIDE } from './model'

test('all the triangles of the column look outside', () => {
  const data = columnShape()
  expect(data.length).toBe(COLUMN_VERTICES * STRIDE)
  for (let i = 0; i < COLUMN_VERTICES; i += 3) {
    const [a, b, c] = [0, 1, 2].map((k) => data.slice((i + k) * STRIDE, (i + k) * STRIDE + 3)) as [number[], number[], number[]]
    const normal = data.slice(i * STRIDE + 5, i * STRIDE + 8)
    const [u, v] = [b, c].map((point) => point.map((value, k) => value - (a[k] ?? 0))) as [number[], number[]]
    const turn = [0, 1, 2].map((k) => (u[(k + 1) % 3] ?? 0) * (v[(k + 2) % 3] ?? 0) - (u[(k + 2) % 3] ?? 0) * (v[(k + 1) % 3] ?? 0))
    expect(turn.reduce((sum, value, k) => sum + value * (normal[k] ?? 0), 0)).toBeGreaterThan(0)
  }
})
