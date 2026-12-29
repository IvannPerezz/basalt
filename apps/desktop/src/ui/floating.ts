import { nextTick, onBeforeUnmount, ref, useId, useTemplateRef, watch } from 'vue'

import { motionFeel, usePresence } from '../motion'

const MARGIN = 8

/**
 * Something that floats next to the button that opens it, or next to the pointer. The template
 * needs an `anchor` around that button and a `panel`.
 */
export function useFloating() {
  const id = useId()
  const open = ref(false)
  const anchor = useTemplateRef<HTMLElement>('anchor')
  const panel = useTemplateRef<HTMLElement>('panel')
  /** A dialog covers the rest of the page, so what it opens has to be inside it. */
  const host = ref<HTMLElement>(document.body)
  let point: DOMRect | undefined

  const mounted = usePresence(open, panel, hidden, place)

  function hidden() {
    return motionFeel() === 'soft'
      ? { scale: 0.92, y: 0, opacity: 0 }
      : { scale: 1, y: -6, opacity: 0 }
  }

  function trigger(): HTMLElement | null {
    return anchor.value?.querySelector('button') ?? null
  }

  function place(element: HTMLElement): void {
    const from = point ?? trigger()?.getBoundingClientRect()
    if (!from) return
    const [width, height] = [element.offsetWidth, element.offsetHeight]
    const above = from.bottom + 6 + height > innerHeight - MARGIN && from.top > height + MARGIN
    const top = above ? from.top - height - 6 : from.bottom + 6
    const wanted = from.left + width > innerWidth - MARGIN ? from.right - width : from.left
    const left = Math.max(MARGIN, wanted)
    element.style.left = `${left}px`
    element.style.top = `${top}px`
    const x = from.left + from.width / 2 - left
    element.style.transformOrigin = `${x}px ${above ? height : 0}px`
  }

  function show(): void {
    host.value = anchor.value?.closest('dialog') ?? document.body
    open.value = true
  }

  function toggle(): void {
    point = undefined
    if (open.value) open.value = false
    else show()
  }

  /** Opens it at the pointer, as a context menu. */
  async function openAt(event: MouseEvent): Promise<void> {
    event.preventDefault()
    point = new DOMRect(event.clientX, event.clientY - 6, 0, 0)
    if (open.value && panel.value) place(panel.value)
    show()
    await nextTick()
  }

  /** After its content changed, so it does not leave the window. */
  function replace(): void {
    if (panel.value) place(panel.value)
  }

  function close(focus = true): void {
    open.value = false
    if (focus && !point) trigger()?.focus()
  }

  function outside(event: Event): void {
    const target = event.target as Node
    if (!panel.value?.contains(target) && !anchor.value?.contains(target)) close(false)
  }
  function scrolled(event: Event): void {
    if (!panel.value?.contains(event.target as Node)) close(false)
  }
  const dismiss = () => close(false)

  function listen(on: boolean): void {
    const change = on ? addEventListener : removeEventListener
    change('pointerdown', outside, true)
    change('scroll', scrolled, true)
    change('resize', dismiss)
  }
  watch(open, async (isOpen) => {
    listen(isOpen)
    if (!isOpen) return
    await nextTick()
    panel.value?.focus()
  })
  onBeforeUnmount(() => listen(false))

  return { id, open, anchor, panel, host, mounted, toggle, openAt, replace, close }
}
