import { nextTick, onBeforeUnmount, ref, useId, useTemplateRef, watch } from 'vue'

import { motionFeel, motionOf, usePresence } from '../motion'

const MARGIN = 8
/** The space at the sides of a page. What would enter it lines up with the other side of its button. */
const GUTTER = 24

/**
 * Something that floats next to the button that opens it, or next to the pointer. The template
 * needs an `anchor` around that button and a `panel`. With `fit` it is as wide as the button.
 */
export function useFloating(fit = false) {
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
    // A card can have more buttons than the one that opens it.
    const own = anchor.value?.querySelector<HTMLElement>('button[aria-haspopup]')
    return own ?? anchor.value?.querySelector('button') ?? null
  }

  function place(element: HTMLElement): void {
    const from = point ?? trigger()?.getBoundingClientRect()
    if (!from) return
    if (fit) element.style.width = `${from.width}px`
    const [width, height] = [element.offsetWidth, element.offsetHeight]
    const above = from.bottom + 6 + height > innerHeight - MARGIN && from.top > height + MARGIN
    // If it fits on no side, it covers the button.
    const lowest = Math.max(MARGIN, innerHeight - MARGIN - height)
    const top = above ? from.top - height - 6 : Math.min(from.bottom + 6, lowest)
    const wanted = from.left + width > innerWidth - GUTTER ? from.right - width : from.left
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

  /** Changes the content. The panel grows or shrinks to the new one, still next to its button. */
  async function change(update: () => void): Promise<void> {
    const element = panel.value
    if (!element) return
    const motion = motionOf(element)
    const before = element.getBoundingClientRect()
    motion.set({ width: before.width, height: before.height })
    update()
    await nextTick()
    place(element)
    const [width, height] = [element.offsetWidth, element.offsetHeight]
    motion.set({ x: before.left - element.offsetLeft, y: before.top - element.offsetTop })
    // While it grows, what does not fit yet must not bring a scrollbar.
    element.style.overflow = 'hidden'
    void motion.to({ x: 0, y: 0, width, height }, 'pop').then(() => (element.style.overflow = ''))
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
    const first = panel.value?.querySelector<HTMLElement>('[autofocus]')
    ;(first ?? panel.value)?.focus({ preventScroll: true })
  })
  onBeforeUnmount(() => listen(false))

  return { id, open, anchor, panel, host, mounted, toggle, openAt, change, close }
}
