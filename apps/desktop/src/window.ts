import { getCurrentWindow } from '@tauri-apps/api/window'
import { onBeforeUnmount, onMounted, ref } from 'vue'

/** False in a normal browser, where the interface can be previewed without a window. */
const native = '__TAURI_INTERNALS__' in window

export const isMac = /Mac/.test(navigator.userAgent)

export function useAppWindow() {
  const focused = ref(true)
  const maximized = ref(false)
  const fullscreen = ref(false)
  const cleanup: (() => void)[] = []
  let gone = false

  async function readSize(): Promise<void> {
    const current = getCurrentWindow()
    ;[maximized.value, fullscreen.value] = await Promise.all([
      current.isMaximized(),
      current.isFullscreen(),
    ])
  }

  onMounted(async () => {
    if (!native) return
    const current = getCurrentWindow()
    // The event of the window, not of the page: a focused video would look like a lost focus.
    const stops = await Promise.all([
      current.onFocusChanged(({ payload }) => {
        focused.value = payload
      }),
      current.onResized(() => void readSize()),
    ])
    if (gone) stops.forEach((stop) => stop())
    else cleanup.push(...stops)
    focused.value = await current.isFocused()
    await readSize()
  })
  onBeforeUnmount(() => {
    gone = true
    cleanup.forEach((stop) => stop())
  })

  const act = (action: 'minimize' | 'toggleMaximize' | 'close') => {
    if (native) void getCurrentWindow()[action]()
  }
  return {
    focused,
    maximized,
    fullscreen,
    minimize: () => act('minimize'),
    toggleMaximize: () => act('toggleMaximize'),
    close: () => act('close'),
  }
}
