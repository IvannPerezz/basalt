import { reactive } from 'vue'

export interface Toast {
  id: number
  kind: 'info' | 'success' | 'error'
  text: string
  action?: { label: string; run: () => void }
}

export const toasts = reactive<Toast[]>([])
let next = 0

/** Errors stay until they are closed. */
export function notify(kind: Toast['kind'], text: string, action?: Toast['action']): void {
  toasts.push({ id: next++, kind, text, ...(action && { action }) })
  if (toasts.length > 4) toasts.shift()
}

export function dismiss(id: number): void {
  const index = toasts.findIndex((toast) => toast.id === id)
  if (index >= 0) toasts.splice(index, 1)
}
