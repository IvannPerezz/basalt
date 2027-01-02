import { reactive } from 'vue'

export interface Toast {
  id: number
  kind: 'info' | 'success' | 'error'
  text: string
  action?: { label: string; run: () => void }
  /** When it is not seen anymore. */
  gone?: () => void
}

export const toasts = reactive<Toast[]>([])
let next = 0

/** Errors stay until they are closed. */
export function notify(kind: Toast['kind'], text: string, action?: Toast['action'], gone?: Toast['gone']): void {
  toasts.push({ id: next++, kind, text, ...(action && { action }), ...(gone && { gone }) })
  if (toasts.length > 4) toasts.shift()?.gone?.()
}

export function dismiss(id: number): void {
  const index = toasts.findIndex((toast) => toast.id === id)
  if (index >= 0) toasts.splice(index, 1)[0]?.gone?.()
}
