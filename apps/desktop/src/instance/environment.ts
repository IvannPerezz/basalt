import type { Variable } from '../ipc/bindings'

/** One variable per line, as `NAME=value`. */
export function parseVariables(text: string): Variable[] {
  return text
    .split('\n')
    .map((line) => line.trim())
    .filter(Boolean)
    .map((line) => {
      const at = line.indexOf('=')
      return at < 0 ? { name: line, value: '' } : { name: line.slice(0, at).trim(), value: line.slice(at + 1) }
    })
}

export const formatVariables = (variables: readonly Variable[]): string =>
  variables.map(({ name, value }) => `${name}=${value}`).join('\n')
