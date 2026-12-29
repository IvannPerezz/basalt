import { ref } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type Category } from '../ipc/bindings'

/** Asked for once. Without connection there are no categories, and the rest still works. */
export const categories = ref<Category[]>([])
let asked = false

export async function loadCategories(): Promise<void> {
  if (asked) return
  asked = true
  try {
    categories.value = await commands.contentCategories()
  } catch (error) {
    asked = false
    console.warn(error)
  }
}

/** Modrinth only has names in English. New ones, and sizes such as "512x+", are shown as they are. */
export function useCategoryName(): (name: string) => string {
  const { tm } = useI18n()
  return (name) => {
    const known = (tm('category') as Record<string, string>)[name]
    const text = known ?? name.replaceAll('-', ' ')
    return text.charAt(0).toUpperCase() + text.slice(1)
  }
}
