import { Earth, Tag, Zap } from '@lucide/vue'
import { describe, expect, it } from 'vitest'

import { en } from '../i18n/en'
import { categoryIcon } from './categoryIcons'

describe('categories', () => {
  it('have an icon', () => {
    // These are names of groups.
    const groups = ['categories', 'features', 'performance impact', 'resolutions']
    const names = Object.keys(en.category).filter((name) => !groups.includes(name))
    expect(names.filter((name) => categoryIcon(name) === Tag)).toEqual([])
    expect(categoryIcon('optimization')).toBe(Zap)
    expect(categoryIcon('Ores and Resources')).toBe(Earth)
    expect(categoryIcon('something new')).toBe(Tag)
  })
})
