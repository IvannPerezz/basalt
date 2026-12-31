import { getCurrentWindow } from '@tauri-apps/api/window'
import { onBeforeUnmount, onMounted, ref } from 'vue'

/** False in a normal browser, where the interface can be previewed without a window. */
const native = '__TAURI_INTERNALS__' in globalThis

export const isMac = /Mac/.test(navigator.userAgent)

/**
 * Whether the user has the window in front. While the page has the keyboard, Windows says that the window does not
 * have it, so both are asked.
 */
export async function inFront(): Promise<boolean> {
  return document.hasFocus() || (native && (await getCurrentWindow().isFocused()))
}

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
    let told = false
    // The event of the window, not of the page: a focused video would look like a lost focus.
    const stops = await Promise.all([
      current.onFocusChanged(({ payload }) => {
        told = true
        focused.value = payload
      }),
      current.onResized(() => void readSize()),
    ])
    if (gone) stops.forEach((stop) => stop())
    else cleanup.push(...stops)
    const front = await inFront()
    // An event that came while asking is newer than the answer.
    if (!told) focused.value = front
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
