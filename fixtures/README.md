# API fixtures

Real responses captured on 2026-12-29, trimmed to the entries that matter. Tests must not depend on
the lists being complete. Field names and values are unmodified, except the SVG icons in
`modrinth/tag_loader.json` and `tag_category.json`, which were emptied, and the people in
`modrinth/members_sodium.json`, who are invented.

| Folder | Source |
|---|---|
| `mojang/` | `piston-meta.mojang.com`: `version_manifest_v2.json`, version JSONs, Java runtimes |
| `fabric/` | `meta.fabricmc.net/v2/versions/loader/...` |
| `quilt/` | `meta.quiltmc.org/v3/versions/loader/...` (kept in the unsorted order of the API) |
| `forge/` | `files.minecraftforge.net/net/minecraftforge/forge/` |
| `forge/install_*`, `forge/version_*`, `neoforge/install_*` | Files inside the official installers, without their images |
| `neoforge/` | `maven.neoforged.net/api/maven/versions/releases/net/neoforged/` |
| `modrinth/` | `api.modrinth.com/v2` |
| `crashes/` | Output of the game with broken test mods or an old Java, without the user folder |

There are no CurseForge fixtures: its API needs a key, and its terms forbid storing responses.
Tests for that provider must use hand-written data.
