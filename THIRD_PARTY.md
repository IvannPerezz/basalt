# Third-party code

Code or assets ported into this repository, with their origin and license. Add a row in the same
commit that ports something. Dependencies from crates.io and npm are not listed here.

| Files | Origin | License |
|---|---|---|
| _None yet_ | | |

## Allowed sources

- `modrinth/code`: only `apps/app`, `apps/app-frontend`, `packages/app-lib`, `packages/ui` and
  `packages/assets` (GPL-3.0-only). Never `packages/assets/branding`, `packages/assets/external`,
  `packages/ui/src/components/brand` or any other Modrinth branding.
- Never copy from `apps/labrinth` (AGPL), or from `path-util`, `modrinth-content-management` and
  `modrinth-skin-rendering`, which declared no license when checked at commit `40db6f5`.
- `IvannPerezz/music-app` (BitChord, GPL-3.0-only), except its own third-party components.
- `IvannPerezz/Tesela`: no license file; used with permission of its author, who owns this project.
