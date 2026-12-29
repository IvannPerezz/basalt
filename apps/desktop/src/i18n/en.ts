import type { ErrorCode } from '../ipc/bindings'

// `satisfies` makes the build fail when a backend error code has no translation.
export const en = {
  app: { version: 'Version {version}' },
  error: {
    io: 'A file could not be read or written.',
    invalid_input: 'Some of the information entered is not valid.',
    cancelled: 'The operation was cancelled.',
    internal: 'Something went wrong. Try again.',
  } satisfies Record<ErrorCode, string>,
}

export type Messages = typeof en
