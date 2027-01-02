# Basalt

Minecraft: Java Edition launcher in Rust, Tauri 2 and Vue 3. Code, comments and commits are in English.

## Commands

| Task | Command |
|---|---|
| Install frontend packages | `npm ci` |
| Run the app | `npm run tauri -- dev` |
| Production build | `npm run tauri -- build` |
| Rust checks | `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` |
| Dependency audit | `cargo deny check` |
| Frontend checks | `npm run lint`, `npm run typecheck`, `npm test`, `npm run build` |
| Regenerate IPC types | `UPDATE_BINDINGS=1 cargo test -p basalt-desktop` |
| Core without UI | `cargo run -p basalt-cli -- --help` |
| Real install check, no account | `cargo run --release -p basalt-cli -- --data-dir <temp> check 26.4.1` (add `--loader forge`) |

Always start Tauri through `npm run tauri`: `scripts/tauri.mjs` injects the identity.

## Architecture

- `identity.json`: only place for the name, identifier, deep link scheme, repository and Microsoft
  application ID (public, not a secret). The
  User-Agent derives from it in `crates/core/src/identity.rs`.
- `crates/*`: all the logic. They never depend on Tauri and must be usable from `crates/cli`.
- `apps/desktop/src-tauri`: thin commands that validate, delegate and convert errors.
- `apps/desktop/src`: Vue. `ipc/bindings.ts` is generated; a test fails when it is stale.
- `apps/desktop/src/motion`: the only place with springs. `motionOf(element)` moves an element and
  `usePresence` keeps it mounted while it leaves. `ui/` has the components and `gallery/` shows them
  in development builds, at `#/gallery`.
- `apps/desktop/src`: `shell/` is what surrounds every screen, `views/` the screens, `stores/` the state
  (Pinia), and `instance/`, `accounts/` and `settings/` the pieces of each area. In a normal browser
  `gallery/examples.ts` answers with invented data, only in development.
- `fixtures/`: real API responses for tests.

Adding a command: write it in `commands.rs`, list it in `collect_commands!` (`lib.rs`) and in
`build.rs`, allow it in `capabilities/main.json`, then regenerate the bindings.

Errors: add the variant to `AppError` and `ErrorCode`; the type check then demands its translation
in `i18n/en.ts` and `i18n/es.ts`. Long tasks report through `TaskReporter`, which limits progress to
about 10 events per second.

- `crates/net`: every download goes through `Client::download_all`, which verifies and renames.
- `crates/minecraft`: `Installer::install` → `Installed::prepare` → `LaunchCommand::build` →
  `GameProcess::start`.
- `crates/loaders`: `Catalog` lists games and versions of each loader; `LoaderInstaller::install` writes
  `versions/<loader>-<game>-<version>/` and then uses `Installer` like any other version.
- `crates/auth`: `AuthClient` talks to the services; `AccountManager` stores accounts and is what the
  rest of the app uses. `AccountManager::session` is the only way to get a token to play.
- `core::paths::safe_join` is the only way to join a path that comes from outside.

- `crates/content`: `ContentProvider` (`Modrinth`, `CurseForge`, and `Sources`, which joins them), dependencies (`resolve`), what a JAR says (`jar`) and safe
  HTML (`markup`). `launcher/src/content` plans, installs and undoes the content of instances.
- `crates/launcher/src/manual.rs`: files that the user has to download from their page. `ManualDialog.vue` shows
  them, and `downloadByHand` waits for them before installing.
- `crates/launcher/src/places.rs`: worlds and servers of an instance. `nbt.rs` reads and writes the format of the game,
  keeping what it does not understand, and `ping.rs` asks a server how it is.
- `crates/launcher/src/content/plugins.rs`: folders of servers that the user registers, and their plugins.
  `apps/desktop/src/servers` has their screens.
- `crates/launcher/src/skins.rs`: skins that the user keeps, in `launcher.db`, and how an account looks. `auth/src/skin.rs`
  reads the textures. `apps/desktop/src/skins` has the 3D view, which is our own WebGL: `model.ts` has the shape of the
  player, `scene.ts` draws it, and `snapshot.ts` makes all the still pictures with one part of the GPU, because a browser
  only gives a few. `birth.ts` is how it leaves the stone: everything there depends only on the time.
- `crates/launcher/src/textures.rs`: textures of the game for the icons of instances. `instance/symbols.ts` says which ones and
  their shape, `isometric.ts` draws them, `recipe.ts` makes the icon and `IconDialog.vue` is the editor.
- `crates/launcher/src/files.rs`: files and screenshots of an instance. `inside` is the only way to a path there: it
  refuses what leaves the game folder, also through links.
- `crates/launcher/src/sharing.rs`: `options.txt` and resource packs that instances share. The shared settings are in
  `shared/options.txt`, and `run/<id>/options.txt` is what the instance had the last time, to know what the user changed.
- `crates/launcher/src/together.rs`: servers, commands and hotbars that instances share. `run/<id>` keeps what each one had.
- `crates/launcher/src/location.rs`: where the data is. Moving it copies, verifies and writes `location.json` in the usual folder.
- `crates/launcher/src/unused.rs`: game files that no instance needs. `trouble.rs`: daily copies of `launcher.db` and the ZIP
  with the diagnosis.
- `crates/launcher/src/shortcut.rs`: shortcuts on the desktop. `upload.rs`: sends a log to mclo.gs.
- `crates/launcher/src/backups.rs`: backups of worlds. `recent.rs`: worlds and servers of the home page.
- `crates/launcher/src/presence.rs`: what Discord shows, with our own client of its local protocol.
- `crates/packs`: reads and writes `.mrpack` files, reads the ZIP files of CurseForge, and says which hosts their
  files can come from.
  `launcher/src/content/pack.rs` installs and updates them, `export.rs` makes them, and
  `launcher/src/foreign.rs` reads the instances of other launchers.
- `src-tauri/src/update.rs`: new versions of the app, from the releases of the repository. `docs/release.md` has how
  to publish one.
- `src-tauri/src/opening.rs`: files and links opened from the system. They only open a dialog or a page.
- `apps/desktop/src/content`: search, project pages and the content tab. `RichText.vue` is the only place
  with `v-html`, and only for HTML that comes from `markup`.
- `crates/launcher`: what the desktop app and `basalt-cli instance` share. `Launcher` keeps instances and
  settings in `launcher.db`, does one thing at a time with each instance and reports it with `Event`.

Data lives in `%LOCALAPPDATA%\Basalt` (or the equivalent); `BASALT_DATA_DIR` changes it for the app. `instances/<id>` is the game folder;
`previous/<id>` holds the files that each change replaced; `run/<id>` holds natives, the argument file and the game output; `accounts.db` holds the accounts; everything else is shared.

## Conventions

- Conventional Commits, small, each one building and passing the tests.
- No `unwrap()`/`expect()` outside tests, no `unsafe` without a `SAFETY` comment.
- No feature that looks finished but is not: hide it and add it to `ROADMAP.md`.
- Record ported code in `THIRD_PARTY.md` in the same commit.
- Commit with the GitHub noreply address. No personal data or secrets in this public repository.

## Decisions

- `tauri-specta` is a release candidate, so it and `specta` are pinned with `=`. Fallback: `ts-rs`.
- TypeScript stays on 6.0: `typescript-eslint` 8.79 does not support 7.
- npm workspaces, not pnpm: nothing extra to install.
- Own accent color. Modrinth's green is part of its identity; only its neutral greys are reused.
- Springs are our own: about 200 lines against a dependency, and they keep the velocity when
  interrupted. Pills change their size with `clip-path`, which does not deform their ends.
- Each design has a name of its own (`appearance.design`). Now there is only `obsidian`, so the setting is hidden. Style
  components through the variables of `style.css` and check them in light and dark.
- What is behind the current option of a menu is `ui/SlideMark.vue`, which slides to the next one.
- Dialogs, menus and toasts are translucent (`.glass`). A menu inside a dialog is
  mounted next to its panel, not in it, or it would not see the page. Text on `.glass` must keep AA
  over a white picture, or a black one in light.
- OLED is the default theme, not the plain dark one. Only what
  differs from the defaults is saved.
- The appearance is saved in `localStorage`, not SQLite: it must be known before the first paint.
- Inter comes inside the app. The page never requests fonts.
- A minimized WebView2 still says that the page is visible: use the window events to pause things.
- Springs bounce a little on purpose.
- Never order or parse game versions as semver; use the Mojang manifest.
- Quilt and NeoForge lists arrive unsorted and must be ordered by us. Fabric and Quilt answer with an
  error for a game they do not support, so ask for the list of games first.
- Forge before 1.5.2 has no installers, nor do the first builds for 1.6.1, and 1.5.2 needs a modified
  game JAR: those are listed as unavailable with the reason.
- Forge processors run with the Java of the game. Files they generate, or that come inside the
  installer, are recorded with their hash in `generated.json`: if one is missing or damaged the
  installer runs again, because they cannot be downloaded.
- In JVM arguments `${version_name}` is the name of the game JAR: Forge uses it to leave that JAR out
  of the module path.
- `check` passes a window size that is not a number, so the loader and the game load completely
  before refusing it. The process is stopped at that message, because NeoForge shows it in a dialog.
- Modrinth search: read `all_project_types`; `project_type` says `mod` for many plugins.
- CurseForge: the key goes only to allowlisted CurseForge hosts, `mediafilez.forgecdn.net` is not a
  way around it, and API responses are never written to disk.
- Its key is kept like the tokens and the window can never read it. `CURSEFORGE_API_KEY` is only read by
  development builds. Without a key, nothing of CurseForge is shown.
- The terms of CurseForge do not allow to store what its API answers, so `LinkTo` only saves the identifiers and the
  names are asked for again after opening the app. There are no fixtures of it: the tests write answers
  with the shape of the documentation.
- Identifiers of CurseForge start with `curseforge:` everywhere outside its client. `Source::of` and `sourceOf`
  read it, so no command needs to say the source of a project.
- A file without an address, or of a project that does not allow it, is never looked for in another way.
  The SHA-1 of what the user downloads is checked on our copy. The original stays in its place.
- A mod that others need is not installed if the same mod id is already there from the other source.
- TLS uses `aws-lc-rs`, the provider rustls recommends; `ring` is deprecated there.
- Existing files are checked by size; `--repair` checks hashes. Files are only renamed into place
  after their hash is verified. Metadata without a stable size always checks the hash.
- Java 9+ gets its arguments from a file in the Windows legacy code page, because `java.exe` does
  not read UTF-8 (user folders have accents). Java 8 gets `CLASSPATH`. The token is never written.
- The game output goes to a file, not a pipe, so the game survives when the launcher closes.
- `default-user-jvm` flags from Mojang apply unless the user sets their own; choosing the memory
  removes only the memory ones.
- The OAuth loopback server listens on both `127.0.0.1` and `::1`, and ignores requests without the
  right `state`.
- Tokens are encrypted in SQLite with a key kept in the credential store of the system. If there is no
  store, sign-in fails: there is no plain text fallback.
- Offline play is allowed only after a connection failure and for a stored account. A revoked session
  or a lost game never falls back to offline.
- The profile decides who can play, not the purchase list, which can be empty with Game Pass.
- `launcher.lock` lets only one launcher use a data folder: two would write the same temporary files.
- A game that was left open is found again by its process id and start time. How it ended is then
  unknown, so it is never shown as a failure. It never hides the window either.
- The console is read from the file by position, only while its page is visible. Nothing is streamed
  through events, so a game that writes a lot cannot flood the window.
- Tokens, session ids and the user folder are hidden when a log is shown or copied. Very old versions
  write the token in their own `logs/latest.log`, which is left as it is.
- Nothing is installed without showing its plan first. A change is all or nothing, the last 10 can be
  undone, and one that was interrupted is recovered at the next start.
- Updates are looked for once, when the app opens, and never installed without asking. While `updaterKey` of
  `identity.json` is empty they do not exist. The signature has to carry its version, so an old release cannot be
  announced as a new one.
- The page decides what to tell with a notice of the system and Rust whether to show it: only if the window is not in
  front. With the window closed while playing there are none.
- The list of content is a `grid`, not a `listbox`, because its rows have buttons.
- An exact version asked by a dependency wins; otherwise a newer installed one stays. An update that would
  break another mod says so (`held_by`) and is not chosen by default.
- After `changeGame` the page installs the new version. Undoing it stops that download first.
- The hash of a modpack file decides, not its size: published packs announce wrong sizes. The size is only
  used for the progress, the free space and to stop a response that never ends.
- The projects of a modpack are found by the SHA-1 of its files: old URLs carry the version number, not its id.
- Updating a modpack keeps the worlds, the mods of the user and the settings that the user changed, and can be
  undone. The game version of an instance with a modpack only changes with the modpack.
- The commands of another launcher are shown, and copied only if the user asks for it.
- Modrinth App, Prism Launcher and CurseForge are always offered when importing, also if they are not found: then their folder
  can be chosen. Their logos only say which one is which. In development, `BASALT_OTHER_LAUNCHERS` is a folder with invented ones.
- The file dialogs open from Rust: the window has no permission to open them nor to read files.
- Our links are `basalt://modrinth/<project>`. `modrinth://` belongs to Modrinth App and is not registered.
- Pictures of projects only come from `cdn.modrinth.com` and `media.forgecdn.net`; other hosts would learn what the
  user looks at.
- The list of servers is the file of the game, so both show the same one. It is only written while the game is closed,
  and one that cannot be read is never replaced.
- A text is only saved if the file still says what it said when it was opened, unless the user decides to replace
  it. Changes that were not saved wait in memory until the app closes.
- Logs are only read in the file editor, because what it shows has the secrets hidden.
- Backups of worlds go to `backups/`, where the game leaves its own.
- Plugins are for servers: the core refuses them in an instance. A server is only a folder that the user registered,
  outside our data. Only its folder of plugins changes, and forgetting the server leaves everything there.
- What a server had before its last change is copied to `previous/<server>`, because it may be on another disk. Only
  that change can be undone. What is known about its plugins stays in memory.
- Paper runs plugins of Spigot and Bukkit, but Folia only its own. A proxy has no game version, so its plugins are not
  filtered by it.
- Sharing settings is off by default and an instance can stay apart. Values go key by key, and only between those with
  the same form: versions write some in different ways, and one that is wrong makes the game forget all of them.
- Only ZIP packs are shared, not those of a modpack, as hard links. Each instance chooses which ones it uses, and one
  that was removed from an instance does not come back to it.
- Servers are shared by their address. Hotbars carry the version of the data of the game and never go to an older one. Of the
  commands, the last 50 stay.
- The data is moved by copying it: the folder that was used before stays until the user deletes it. If the folder is not there
  the app says so, and does not start with an empty one by itself.
- A build for users writes its log to `logs/basalt.log`, up to 1 MiB. The diagnosis hides tokens, IP addresses and the folder of the user.
- Shortcuts call the app with `--play <instance>`, not with a link: pages can open links, so those never start a game.
- A log is only sent to mclo.gs after a dialog. It also hides IP addresses, and what allows to delete it stays in memory.
- A backup comes back as another world, never over the one that is there.
- The servers that were joined are read from the output of the game when it ends, so those of its own menu count too.
- `--server` does not look for the port in the DNS in old versions, so we do it and pass the result.
- Discord is off by default and only learns the version, the loader and since when. `discordAppId` of `identity.json` is
  public; while it is empty the setting is hidden.
- A group of content keeps the project, not the file, so new versions stay in it. An unknown file goes by its path.
- The colors of the text editor are drawn behind a normal `textarea` whose text is transparent, only for the lines in view.
- The skins of the game are read from an installed version: they are not ours to distribute.
- Resource packs that are folders are not shared: people edit them, and a copy in each instance would be different.
- Java keeps the plugins of a running server open in Windows, so changing them fails with `file_in_use`.
- On Windows a window does not have the focus while its page has it, so `isFocused` alone is wrong: use `inFront`.
- `icon.icns` keeps the margin that macOS wants. The other icons are `app-icon.svg` without it (`viewBox="64 64 896 896"`),
  or they look smaller than the rest in the taskbar.
- The icon of an instance is drawn again as a 128 px PNG in the page, so no path or metadata arrives.
- An icon keeps how it was made in a text chunk of its own PNG (`note.ts`), so it can be edited again and nothing else is saved.
- In the icons, blocks are isometric, creatures are seen almost from the front and items are flat, like in the game.
- The textures of the icons are read from an installed version: they are not ours to distribute. Without one, the program of the
  last version is downloaded, only if the user asks for it, and it stays as part of that version.
- Changing a skin or a cape is sent only once: insisting after a 429 can suspend the account of the player.
  It is seen at once and goes back if it is refused. Of the capes chosen meanwhile, only the last one is sent.
- All the skins look to the left. Their canvases have twice the pixels that are seen, or they look blurry in a small window.
- The game has each of its skins with both kinds of arms: only its own one is listed.
- Skins are drawn again before saving or sending them, so only their pixels stay. The old ones of 64×32 become
  64×64, with the other arm and leg as a mirror, like in the game.
- A skin texture is named after the SHA-256 of its file, without the zeros at the start, so it is verified like any download.
  The names of some official capes are not their hash, so capes are not verified.
- Faces of authors follow the same rule as any picture: those of other hosts are not loaded, and their initial is shown.
- The changes of a project are asked for in groups of 20 versions, and the files of one release that say the same are shown once.
- Versions of the game are grouped as `26.4.x` only to show them, in the order of the Mojang manifest.
- CurseForge takes at most 4 versions of the game in one search, so the filters keep the last 4.
- The Windows installer puts the program in `Programs\<name>`: its own default is our data folder. The box of the uninstaller that
  deletes the data only removes what the web view keeps, not the instances nor the accounts.
- The settings of an instance are saved by themselves, like those of the app. While its name is empty, the one it had stays.
- Without an account, the home page only has the name, the ways to sign in and a statue. It becomes the skin on the whole page for who signs in there, and
  once each time that the app opens with an account. A click or Escape skips it.
- The home page takes the skin from the last profile that was read: only the page of skins asks for it again.
- The skins that an account had on are kept with their texture, because the services only say the current one. They are
  deleted with the account.
- The capes are only the official ones of the account, and they do not depend on the skin.
- In development, `?signed-out` starts the invented data without an account, and `?no-instances` without instances.
- In the page of skins the player stands on a column of basalt, drawn in the same 3D scene. In the home page it floats.
- The letters of the greeting (`ui/pixelLetters.ts`) are our own drawing: the font of the game is not ours to distribute.
- The settings are a dialog over the page, not a page, so nobody loses where they were. It draws the buttons of the window again,
  because those of the page are blurred behind it.
- Every language has to have the same texts, values and plurals as `en.ts`: a test checks it. Flags are our own drawings,
  because Windows has none.
- A new version is told with a notice. When the notice goes, a button stays above the settings until the app is updated.
- "Skip minor warnings" only skips a plan that adds finished files. One that replaces something, has a problem or needs the user is
  always shown.
