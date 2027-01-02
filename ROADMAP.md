# Roadmap

The UI never shows anything listed here.

- [x] Phase 1: vanilla engine
- [x] Phase 2: accounts. Signing in with a real account works, and a vanilla game starts with it
- [x] Phase 3: loaders. Every version of the matrix loads the game. Left:
  - Reach the menu with each loader and a real account
- [ ] Phase 4: base UI. Built; a vanilla game was started from it. Left:
  - Check whether the Windows 11 snap layouts menu is feasible; ask before adding native code
  - The message for duplicate mods comes from old Forge texts and has not been seen in a real game
- [ ] Phase 5: Modrinth. Built and tested with the real service, also dropping files; playing with
      mods and a real account was not tested yet
- [ ] Phase 6: modpacks. Built and tested with real packs of 48 and 311 mods; playing them with a
      real account was not tested yet. Left:
  - Check with an installed build that `.mrpack` files and `basalt://` links open the app; until then only
    tested by passing them to the program
  - Importing was tested with folders made from each format, not with a real installation of each launcher
- [ ] Phase 7: CurseForge. Built and tested only with invented answers that follow its documentation: there
      is no key yet. The real service was only asked to refuse a wrong key. Left, when there is one:
  - Check the search, the filters, the names of the sections, the fingerprints and the pictures with
    real answers
  - Complete a real modpack with restricted files through the dialog, which is what closes this phase
  - ZIP packs open from the file dialog. Dropping one on the window does nothing, because a `.zip` can also be
    a resource pack
- [ ] Phase 8: parity. Worlds, servers, files, screenshots, skins and plugins of servers are built. The comparison with
    Modrinth App is in `docs/parity.md`. Left:
  - Opening a world or a server directly was not tested with the game
  - The worlds of the tests are made by us. Check one of 26.x, whose `level.dat` moved some values
  - The pictures of the tests are made by us, not by the game
  - Changing the skin works with the real service. Changing the cape was only tested with an invented one
  - Plugins were tested with an invented folder, not with a server that is running. Those of CurseForge do not say
    which software they are for, so they are taken as Bukkit ones
  - Shared settings, servers, commands and hotbars were tested without the real game.
  - German, French, Italian and Portuguese were not reviewed by native speakers
  - Discord: the real one accepts our application, but what it shows was only tested with an invented server
  - Uploading to mclo.gs was only tested with an invented service: the real one was asked for its errors and limits
  - Shortcuts of macOS and Linux were not opened, only written by the tests
- [ ] Phase 9: release. The installers, the updates and the notices of the system are built. Left:
  - Installing a signed version over an older one was not tested yet. Now there are two published versions to do it
  - Notices were not seen on macOS and Linux
