import { i18n } from './i18n'
import type { ErrorCode, IpcError } from './ipc/bindings'
import { notify } from './ui/toasts'

export function isIpcError(error: unknown): error is IpcError {
  return typeof error === 'object' && error !== null && 'code' in error && 'message' in error
}

export function errorCode(error: unknown): ErrorCode {
  return isIpcError(error) ? error.code : 'internal'
}

/** Text for the user. The original goes to the console, because it is in English. */
export function errorText(error: unknown): string {
  console.error(isIpcError(error) ? `${error.code}: ${error.message}` : error)
  return i18n.global.t(`error.${errorCode(error)}`)
}

/** Shows an error, unless it was the user who cancelled. */
export function report(error: unknown): void {
  if (errorCode(error) !== 'cancelled') notify('error', errorText(error))
}
