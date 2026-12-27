# The game on Steam

Prepared, nothing published. It needs a Steamworks account and an app number of our own, which cost money and are
the owner's decision.

**Friends** work already with Valve's test app 480: start the game with Steam running; a friend takes "Join game" in
Steam's friends list. The line to Steam is in `unreal/Source/FFLink/Private/FFSteam.cpp`.

**Install and updates** (once there is an app number)
1. Put the number into `unreal/Config/DefaultGame.ini`, `[FFSteam] AppId`.
2. `python unreal/make.py package --shipping`, and copy the folder `Windows` of that build to `tools/steam/content`.
3. Write the two numbers into `app_build.vdf`. With Steam's SDK: `steamcmd +login ACCOUNT +run_app_build FULL\PATH\app_build.vdf +quit`.
   Look at the list in `output`, then set `"Preview" "0"` and run it again.
4. On the partner site: launch option `FactoryFighter.exe`; players get each new upload by themselves once it is set live.

Everybody needs the same version of the game to play together. Steam keeps friends up to date; a server of one's own
(`tools/server`) has to be updated by hand.

**Saves in Steam Cloud** need no code. Partner site, Steam Cloud, Auto-Cloud: root `WinAppDataLocal`, path
`FactoryFighter/Saved/Worlds`, pattern `*`, subfolders too. Only a shipping build keeps the worlds there.

**Achievements** need the app number first: they are listed on the partner site, and the game then reports what
`crates/screens/src/awards.rs` already counts.
