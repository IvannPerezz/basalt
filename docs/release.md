# Publishing a version

## Once: the key of the updates

Installed apps only accept versions signed with this key. If it is lost, they can never be updated again.

1. Create it outside the repository, with a password:

   ```
   npm run tauri -- signer generate -w <folder outside the repository>/basalt.key
   ```

2. Keep the file and its password in a safe place, with a copy.
3. Add both to the secrets of the repository on GitHub, as `TAURI_SIGNING_PRIVATE_KEY` and
   `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. Put the content of `basalt.key.pub`, which is public, in `updaterKey` of `identity.json`.

While `updaterKey` is empty the app does not look for updates and does not mention them.

## Each version

1. Change `version` in `Cargo.toml` and commit it.
2. Create the tag `v<version>` and push it. `release.yml` builds the installers and leaves them in a draft.
3. Try the installers, write the notes and publish the draft. The installed apps find it from then on.

The installers are not signed with a certificate of Windows or Apple, so both systems warn about them.
