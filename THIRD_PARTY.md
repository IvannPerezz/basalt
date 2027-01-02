# Third-party code

Code or assets ported into this repository, with their origin and license. Add a row in the same
commit that ports something. Dependencies from crates.io and npm are not listed here.

| Files | Origin | License |
|---|---|---|
| `apps/desktop/src/style.css` (neutral greys and text colors) | `modrinth/code`, `packages/assets/styles/variables.css`, commit `40db6f5` | GPL-3.0-only |
| `apps/desktop/src/ui/WindowControls.vue` (drawing and states) | `IvannPerezz/music-app`, `renderer/styles.css` and `renderer/app.js`, commit `b5b87cd` | GPL-3.0-only |
| `crates/launcher/src/foreign.rs` (where each launcher keeps its instances and the fields that matter; the code is new) | `modrinth/code`, `packages/app-lib`, `main` branch in December 2026 | GPL-3.0-only |
| `apps/desktop/src/content/DiscordIcon.vue` (drawing) | `tabler/tabler-icons`, `brand-discord`, version 3.34.0 | MIT |
| `apps/desktop/src/instance/LauncherLogo.vue` (logos of Modrinth and CurseForge, only to say which launcher is which) | `simple-icons/simple-icons`, version 16.42.0 | CC0-1.0; the trademarks belong to their owners |
| `apps/desktop/src/instance/prism-launcher.svg` (logo of Prism Launcher, for the same) | `PrismLauncher/PrismLauncher`, `program_info/org.prismlauncher.PrismLauncher.svg`, by AutiOne, Boba, ely, Fulmine, gon sawa, Pankakes, tobimori and Zeke | CC-BY-SA-4.0 |
| Inter typeface, bundled from `@fontsource-variable/inter` | `rsms/inter` | OFL-1.1 |
| Archivo typeface, bundled from `@fontsource-variable/archivo` | `Omnibus-Type/Archivo` | OFL-1.1 |

## Allowed sources

- `modrinth/code`: only `apps/app`, `apps/app-frontend`, `packages/app-lib`, `packages/ui` and
  `packages/assets` (GPL-3.0-only). Never `packages/assets/branding`, `packages/assets/external`,
  `packages/ui/src/components/brand` or any other Modrinth branding.
- Never copy from `apps/labrinth` (AGPL), or from `path-util`, `modrinth-content-management` and
  `modrinth-skin-rendering`, which declared no license when checked at commit `40db6f5`.
- `IvannPerezz/music-app` (BitChord, GPL-3.0-only), except its own third-party components.
- `IvannPerezz/Tesela`: no license file; used with permission of its author, who owns this project.
