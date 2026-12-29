# Basalt

Free and open source launcher for Minecraft: Java Edition, written in Rust, Tauri and Vue.

- Instances apart from each other, with Vanilla, Fabric, Quilt, Forge or NeoForge.
- Mods, resource packs, data packs, shaders and modpacks from Modrinth and CurseForge, with their dependencies and
  updates. The last changes can be undone.
- `.mrpack` files, and instances of other launchers.
- Worlds, servers, screenshots, logs, files, skins and plugins of servers.
- Windows, Linux and macOS, in English and Spanish.

It needs a Microsoft account that owns the game. CurseForge needs a key of the user, in the settings.

Not ready for daily use yet: see [TODO.md](TODO.md).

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
Not affiliated with Modrinth or CurseForge either.
