import type { ErrorCode } from '../ipc/bindings'

// `satisfies` makes the build fail when a backend error code has no translation.
export const en = {
  app: { version: 'Version {version}' },
  window: { minimize: 'Minimize', maximize: 'Maximize', restore: 'Restore', close: 'Close' },
  play: {
    install: 'Install',
    installing: 'Installing {percent}%',
    play: 'Play',
    starting: 'Starting…',
    stop: 'Stop',
  },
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
    rate_limited: 'Too many attempts. Wait a few minutes and try again.',
    sign_in_failed: 'Microsoft could not complete the sign-in. Try again.',
    sign_in_declined: 'The sign-in was cancelled.',
    sign_in_timeout: 'The sign-in took too long. Start it again.',
    sign_in_expired: 'Your session has expired. Sign in again.',
    xbox_banned: 'This account is banned from Xbox. Check its status at xbox.com.',
    xbox_no_profile: 'This account has no Xbox profile. Create one at xbox.com and try again.',
    xbox_region: 'Xbox is not available in the country of this account.',
    xbox_age_verification: 'This account must verify its age at xbox.com.',
    xbox_child_account: 'This is a child account. An adult must add it to a Microsoft family group.',
    xbox_denied: 'Xbox did not allow this account to sign in.',
    app_not_approved: 'Mojang has not approved this app yet, so it cannot sign in to Minecraft.',
    game_not_owned: 'This account does not own Minecraft: Java Edition. With Game Pass, open the official launcher once first.',
    no_game_profile: 'This account has no player name yet. Open the official launcher once to create it.',
    secret_storage: 'The credential store of the system is not available, so the session cannot be saved safely.',
    busy: 'This instance is being installed or played.',
    already_running: 'Another launcher is already using these files. Close it first.',
    no_account: 'Sign in with a Microsoft account to play.',
    hook_failed: 'One of the commands that run before or after the game has failed.',
    cancelled: 'The operation was cancelled.',
    internal: 'Something went wrong. Try again.',
  } satisfies Record<ErrorCode, string>,
}

export type Messages = typeof en
