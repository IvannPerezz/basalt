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
  A launcher for Minecraft: Java Edition. Free, open source, and for Windows, macOS and Linux.
</p>

![Home page, with your player and the last instance you opened](docs/screenshots/home.png)

Basalt shows you what an install or an update is going to change before it touches anything, and lets you undo it
afterwards. It searches Modrinth and CurseForge together, brings back worlds from their backups and can also take care of
the plugins on your own server. It works with Fabric, Quilt, Forge, NeoForge and plain vanilla.

> [!NOTE]
> Basalt is still a pre-release. You can sign in with Microsoft and play, but some parts have had little use with the real
> game so far, and the way it stores things may still change. [ROADMAP.md](ROADMAP.md) says what is missing.

## Finding mods

![Searching for mods, with filters for version, loader and category](docs/screenshots/discover.png)

Mods, modpacks, resource packs, data packs and shaders are all in one search. Results come from Modrinth and, if you add
a key, from CurseForge as well. When a mod needs other mods, Basalt finds them too, and it notices if you already have
one of them from the other site.

Before anything is installed, you see the list of files that will be added, replaced or removed. Updates work the same
way: if a new version would break another mod, it tells you and leaves that one unticked.

## Looking after an instance

![The mods of an instance](docs/screenshots/instance.png)

If an update goes wrong, press undo. Basalt remembers the last ten changes you made to an instance's content. If one of
them fails halfway, your files stay as they were.

You can also back up a world and restore it from the launcher. The restored copy appears next to the original and never
replaces it.

Already using another launcher? You can import your instances from Modrinth App, Prism Launcher, MultiMC, CurseForge,
ATLauncher or the official one. They are copied, and the originals are left alone. Modpacks can be installed and exported
as `.mrpack` files.

## Making it yours

![Choosing an icon for an instance](docs/screenshots/icon.png)

Each instance can have its own icon: up to three letters, a picture, or one of 168 blocks, items and mobs taken from the
game you have installed. The background can be a plain color or a gradient of any two.

![Skins in 3D, with the ones you have saved](docs/screenshots/skin-library.png)

Type the name of any player to get their skin and keep a copy of it. Basalt also remembers the skins you have worn, so
you can go back to an old one.

![The player breaking out of the stone](docs/screenshots/greeting.png)

And this is how it says hello when you open it.

<details>
<summary>More screenshots</summary>

![The library, with instances in groups](docs/screenshots/library.png)

![The page of a mod](docs/screenshots/project.png)

![Java and memory settings of an instance](docs/screenshots/settings.png)

</details>

## If you run a server

Point Basalt at the folder of a Paper, Spigot, Folia or Velocity server and it will find, install and update its plugins.
It only touches the plugins folder.

## Your data

Your session is stored encrypted, with a key kept by your operating system. If you share a log, tokens, IP addresses and
your user folder are hidden first. Discord status is off unless you turn it on.

## Compared with other launchers

| | Basalt | Modrinth App | Prism Launcher |
|---|---|---|---|
| Search and install from Modrinth | Yes | Yes | Yes |
| Search and install from CurseForge | Yes, with your own key | No, only imports its profiles | Yes |
| Undo changes to the content | Yes, the last 10 | No | No |
| Back up a world | Yes | Yes | No |
| Restore that backup from the launcher | Yes | No | No |

## Install

Download the installer for your system from [Releases](https://github.com/IvannPerezz/basalt/releases/latest): `.exe` for
Windows, `.dmg` for macOS, and `.AppImage` or `.deb` for Linux. They are not signed with a Windows or Apple certificate, so
expect a warning the first time you open one.

You need a Microsoft account that owns Minecraft. To use CurseForge, get [a free key](https://console.curseforge.com) and
paste it in Settings.

## Build it yourself

You need Rust, Node 24 or newer and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).

```
npm ci
npm run tauri -- build
```

The interface is written in Vue and everything else in Rust. [DEVELOPMENT.md](DEVELOPMENT.md) explains how the code is
organised and why, and [docs/release.md](docs/release.md) how a version is published.

## License

[GPL-3.0-only](LICENSE). The work of others that Basalt uses is listed in [THIRD_PARTY.md](THIRD_PARTY.md).

NOT AN OFFICIAL MINECRAFT PRODUCT. NOT APPROVED BY OR ASSOCIATED WITH MOJANG OR MICROSOFT.
Basalt is not affiliated with Modrinth, CurseForge or Prism Launcher either.
