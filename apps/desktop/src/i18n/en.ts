import type { ErrorCode } from '../ipc/bindings'

// `satisfies` makes the build fail when a backend error code has no translation.
export const en = {
  app: { version: 'Version {version}' },
  error: {
    io: 'A file could not be read or written.',
    invalid_input: 'Some of the information entered is not valid.',
    invalid_data: 'A file is damaged or has an unexpected format.',
    unsafe_path: 'A file was blocked because its path is not safe.',
    not_found: 'It could not be found.',
    network: 'Could not connect. Check your internet connection.',
    hash_mismatch: 'A downloaded file arrived damaged.',
    disk_full: 'There is not enough disk space.',
    java_unavailable: 'No compatible Java version was found.',
    cancelled: 'The operation was cancelled.',
    internal: 'Something went wrong. Try again.',
  } satisfies Record<ErrorCode, string>,
}

export type Messages = typeof en
