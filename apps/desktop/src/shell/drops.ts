import { getCurrentWebview } from '@tauri-apps/api/webview'
import { onBeforeUnmount, onMounted, ref, type Ref } from 'vue'

/** Files dropped on the window while a screen is there. Says whether they are over it. */
export function useDrops(receive: (paths: string[]) => void): Ref<boolean> {
  const over = ref(false)
  let stop: (() => void) | undefined
  let gone = false
  onMounted(async () => {
    const end = await getCurrentWebview().onDragDropEvent(({ payload }) => {
      if (payload.type === 'enter') over.value = payload.paths.length > 0
      else if (payload.type !== 'over') over.value = false
      if (payload.type === 'drop') receive(payload.paths)
    })
    if (gone) end()
    else stop = end
  })
  onBeforeUnmount(() => {
    gone = true
    stop?.()
  })
  return over
}
