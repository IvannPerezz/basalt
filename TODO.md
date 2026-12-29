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
  - Change the game or loader version of an instance (phase 5, it needs to know its mods)
  - Upload logs to mclo.gs, instance tabs for content, files, worlds and servers (phases 5 and 8)
- [ ] Phase 5: Modrinth
- [ ] Phase 6: modpacks
- [ ] Phase 7: CurseForge. Blocked until there is a `CURSEFORGE_API_KEY`
- [ ] Phase 8: parity, including the Screenshots page and instance tab of Modrinth App
- [ ] Phase 9: release
