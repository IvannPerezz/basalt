<p align="center">
  <img src="apps/desktop/src-tauri/icons/128x128@2x.png" alt="" width="128">
</p>
<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/images/wordmark-dark.svg">
    <img src="docs/images/wordmark-light.svg" alt="Basalt" height="56">
  </picture>
</p>
<p align="center">
  Free and open source launcher for Minecraft: Java Edition.<br>
  Rust, Tauri and Vue. Windows, Linux and macOS.
</p>

![Home page, with the player and the last instance](docs/images/home.png)

> [!NOTE]
> **Status: pre-release (0.x), in active development.** The core and the interface are implemented and covered by
> automated tests on the three systems. Playing with a real account is not verified yet: it waits for Mojang to enable
> the application. Behaviour and data formats can still change between versions. What is left is in [TODO.md](TODO.md).

## What it does

- **Instances** apart from each other, with Vanilla, Fabric, Quilt, Forge or NeoForge, and Java downloaded for you.
- **Mods, resource packs, data packs, shaders and modpacks** from Modrinth and CurseForge, with their dependencies.
- **Modpacks**: install, update and export `.mrpack` files.
- **Worlds, servers, screenshots, logs and files** of each instance, without leaving the launcher.
- **Skins and capes**, with a 3D preview and the skin of any player by their name.
- **Plugins** for the folders of your own Paper, Velocity and similar servers.
- **Import** from Prism, MultiMC, CurseForge, Modrinth App, ATLauncher and the official launcher. It copies, and never
  changes the original.

## What is different

- **You see it before it happens.** Installing, updating or changing the version of the game shows a plan first, also
  with what would stop working.
- **You can go back.** The last 10 changes to the content of an instance can be undone. If one fails halfway, nothing
  changes.
- **Modrinth and CurseForge in the same search**, and a mod is not installed twice because it is in both.
- **Backups of worlds that can be restored** from the launcher, always as another world, never over the one you have.
- **Two designs**, each with OLED, dark and light themes.
- **Private by default.** Tokens are encrypted, logs hide them before you share anything, and Discord is off until you
  turn it on.

| | Basalt | Modrinth App | Prism Launcher |
|---|---|---|---|
| Search and install from Modrinth | Yes | Yes | Yes |
| Search and install from CurseForge | Yes, with your own key | No, only imports its profiles | Yes |
| Undo changes to the content | Yes, the last 10 | No | No |
| Back up a world | Yes | Yes | No |
| Restore that backup from the launcher | Yes | No | No |
| Hosting, friends and shared instances | No | Yes | No |

## Screenshots

| Greeting | Skins |
|---|---|
| ![The player leaves the stone when the launcher opens](docs/images/greeting.png) | ![Skins in 3D, with those of other players](docs/images/skins.png) |
| **Library** | **Instance** |
| ![Instances in groups](docs/images/library.png) | ![Mods of an instance](docs/images/instance.png) |
| **Discover** | **Project** |
| ![Search of mods with filters](docs/images/discover.png) | ![Page of a project](docs/images/project.png) |
| **Settings of an instance** | **The other design** |
| ![Java and memory of an instance](docs/images/settings.png) | ![The same instance in the Basalt design](docs/images/design.png) |

## Install it

The first version is not published yet. When it is, the installers will be in
[Releases](https://github.com/IvannPerezz/basalt/releases). They are not signed with a certificate of Windows or Apple,
so both systems will warn about them.

You need a Microsoft account that owns the game. CurseForge needs [a key of your own](https://console.curseforge.com),
in the settings; without it, everything else works.

## Build it

Needs Rust, Node 24 or newer and the [requirements of Tauri](https://tauri.app/start/prerequisites/).

```
npm ci
npm run tauri -- build
```

[DEVELOPMENT.md](DEVELOPMENT.md) has the architecture and the decisions, and [docs/release.md](docs/release.md) how a
version is published.

## License

[GPL-3.0-only](LICENSE). Third-party notices: [THIRD_PARTY.md](THIRD_PARTY.md).

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
Not affiliated with Modrinth, CurseForge or Prism Launcher either.
