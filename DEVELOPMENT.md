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

Always start Tauri through `npm run tauri`: `scripts/tauri.mjs` injects the identity.

## Architecture

- `identity.json`: only place for the name, identifier, deep link scheme and repository. The
  User-Agent derives from it in `crates/core/src/identity.rs`.
- `crates/*`: all the logic. They never depend on Tauri and must be usable from `crates/cli`.
- `apps/desktop/src-tauri`: thin commands that validate, delegate and convert errors.
- `apps/desktop/src`: Vue. `ipc/bindings.ts` is generated; a test fails when it is stale.
- `fixtures/`: real API responses for tests.

Adding a command: write it in `commands.rs`, list it in `collect_commands!` (`lib.rs`) and in
`build.rs`, allow it in `capabilities/main.json`, then regenerate the bindings.

Errors: add the variant to `AppError` and `ErrorCode`; the type check then demands its translation
in `i18n/en.ts` and `i18n/es.ts`. Long tasks report through `TaskReporter`, which limits progress to
about 10 events per second.

## Conventions

- Conventional Commits, small, each one building and passing the tests.
- No `unwrap()`/`expect()` outside tests, no `unsafe` without a `SAFETY` comment.
- No feature that looks finished but is not: hide it and add it to `TODO.md`.
- Record ported code in `THIRD_PARTY.md` in the same commit.
- Commit with the GitHub noreply address. No personal data or secrets in this public repository.

## Decisions

- `tauri-specta` is a release candidate, so it and `specta` are pinned with `=`. Fallback: `ts-rs`.
- TypeScript stays on 6.0: `typescript-eslint` 8.79 does not support 7.
- npm workspaces, not pnpm: nothing extra to install.
- Own accent color. Modrinth's green is part of its identity; only its neutral greys are reused.
- Never order or parse game versions as semver; use the Mojang manifest.
- Quilt and NeoForge lists arrive unsorted and must be ordered by us.
- Modrinth search: read `all_project_types`; `project_type` says `mod` for many plugins.
- CurseForge: the key goes only to allowlisted CurseForge hosts, `mediafilez.forgecdn.net` is not a
  way around it, and API responses are never written to disk.
- The OAuth loopback server listens on both `127.0.0.1` and `::1`.
