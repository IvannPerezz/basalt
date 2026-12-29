# Pending work

The UI never shows anything listed here.

- [x] Phase 1: vanilla engine
- [ ] Phase 2: accounts. Built and tested against local servers. The last step of the real sign-in
      answers 403 until Mojang approves the application ID; then check that the game reaches the menu
- [x] Phase 3: loaders. Every version of the matrix loads the game; reaching the menu waits for the
      same approval as phase 2
- [ ] Phase 4: base UI. Includes what the launch engine still lacks: hooks, live console with
      levels (the game writes to a file), crash explanations, one launcher at a time per data folder
      (two would write the same temporary files) and removal of old Java runtimes. Check whether the Windows 11 snap layouts menu is feasible; ask before
      adding native code
- [ ] Phase 5: Modrinth
- [ ] Phase 6: modpacks
- [ ] Phase 7: CurseForge. Blocked until there is a `CURSEFORGE_API_KEY`
- [ ] Phase 8: parity, including the Screenshots page and instance tab of Modrinth App
- [ ] Phase 9: release
