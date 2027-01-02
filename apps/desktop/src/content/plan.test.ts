import { expect, it } from 'vitest'

import type { InstallPlan, PlanItem } from '../ipc/bindings'
import { onlyAdds } from './plan'

const item: PlanItem = {
  project: { id: 'a', title: 'A' } as PlanItem['project'],
  kind: 'mod',
  version: '1',
  number: '1.0',
  channel: 'release',
  size: 1,
  manual: false,
}
const plan = (part: Partial<PlanItem> = {}, problems: InstallPlan['problems'] = []): InstallPlan => ({
  items: [item, { ...item, ...part }],
  optional: [],
  problems,
})

it('installs at once only what adds finished files', () => {
  expect(onlyAdds(plan())).toBe(true)
  expect(onlyAdds(plan({ replaces: '0.9' }))).toBe(false)
  expect(onlyAdds(plan({ manual: true }))).toBe(false)
  expect(onlyAdds(plan({ channel: 'beta' }))).toBe(false)
  expect(onlyAdds(plan({}, [{ kind: 'conflict', project: 'A', with: 'B' }]))).toBe(false)
  expect(onlyAdds({ items: [], optional: [], problems: [] })).toBe(false)
  expect(onlyAdds(undefined)).toBe(false)
})
