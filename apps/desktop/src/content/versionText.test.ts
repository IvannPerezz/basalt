import { expect, it } from 'vitest'

import { shortVersion, versionStep } from './versionText'

it('leaves out the game and the loader', () => {
  expect(shortVersion('mc1.21.1-0.8.15-fabric', '1.21.1')).toBe('0.8.15')
  expect(shortVersion('1.12.5+26.4.1-fabric', '26.4.1')).toBe('1.12.5')
  expect(shortVersion('1.8.14-beta.1+1.21.1-fabric', '1.21.1')).toBe('1.8.14-beta.1')
  expect(shortVersion('0.116.11+1.21.1', '1.21.1')).toBe('0.116.11')
  expect(shortVersion('v3.2', '1.21.1')).toBe('v3.2')
})

it('never hides the difference', () => {
  expect(shortVersion('1.21.1', '1.21.1')).toBe('1.21.1')
  expect(versionStep('1.0-fabric', '1.0+1.21.1', '1.21.1')).toEqual(['1.0-fabric', '1.0+1.21.1'])
  expect(versionStep('mc1.21.1-0.8.14-fabric', 'mc1.21.1-0.8.15-fabric', '1.21.1')).toEqual(['0.8.14', '0.8.15'])
})
