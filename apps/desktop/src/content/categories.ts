import { reactive } from 'vue'
import { useI18n } from 'vue-i18n'

import { commands, type Category, type Source } from '../ipc/bindings'

/** Asked for once. Without connection there are no categories, and the rest still works. */
export const categories = reactive<Record<Source, Category[]>>({ modrinth: [], curseforge: [] })

export async function loadCategories(source: Source): Promise<void> {
  if (categories[source].length) return
  try {
    categories[source] = await commands.contentCategories(source)
  } catch (error) {
    console.warn(error)
  }
}

/** The sources only have names in English. New ones, and sizes such as "512x+", are shown as they are. */
export function useCategoryName(): (name: string) => string {
  const { tm } = useI18n()
  return (name) => {
    const known = (tm('category') as Record<string, string>)[name]
    const text = known ?? name.replaceAll('-', ' ')
    return text.charAt(0).toUpperCase() + text.slice(1)
  }
}
