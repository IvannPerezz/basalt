# Pending work

The UI never shows anything listed here.

- [x] Phase 1: vanilla engine
- [ ] Phase 2: accounts. Built and tested against local servers. The last step of the real sign-in
      answers 403 until Mojang approves the application ID; then check that the game reaches the menu
- [x] Phase 3: loaders. Every version of the matrix loads the game; reaching the menu waits for the
      same approval as phase 2
- [ ] Phase 4: base UI. Built; playing from the UI waits for the same approval as phase 2. Left:
  - Check whether the Windows 11 snap layouts menu is feasible; ask before adding native code
  - The message for duplicate mods comes from old Forge texts and has not been seen in a real game
  - Upload logs to mclo.gs, instance tabs for files, worlds and servers (phase 8)
- [ ] Phase 5: Modrinth. Built and tested with the real service, also dropping files; playing with
      mods waits for the same approval as phase 2. Left:
  - Plugins (phase 8) are not in the search
- [ ] Phase 6: modpacks. Built and tested with real packs of 48 and 311 mods; playing waits for the same
      approval as phase 2. Left:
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
- [ ] Phase 8: parity, including the Screenshots page and instance tab of Modrinth App
- [ ] Phase 9: release
