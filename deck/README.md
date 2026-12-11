# PlayRO on the Steam Deck

There are two ways to run PlayRO on a Steam Deck:

1. **The Linux AppImage** (recommended): `linux/build.sh` builds `PlayRO-x86_64.AppImage` on a Mac or Linux PC with
   Docker. Copy it to the Deck, put your game files in `~/Games/PlayRO`, and add the AppImage to Steam as a non-Steam
   game. BUILDING.md "Linux / Steam Deck (AppImage)".
2. **The native Deck host** (this folder): `deck/host` (the `nostalre-deck` executable), built on the Deck itself
   inside a Steam Runtime "sniper" SDK distrobox. It is the older route and the one the AppImage's Linux host grew
   out of; `linux/host` reuses its keyboard, lifecycle and pad modules, and `deck/servers/build-servers.sh` builds
   the servers for both.

What the native host does:

- No login. The host creates the same `player` / `ragnarokoffline` account (GM 99) as iOS, makes the first character
  `Player` on first launch and goes straight into the game. Later launches land on character select.
- rAthena runs in-process. login, char and map are ELF shared objects with the iOS embedding (RA_EMBEDDED,
  entry.cpp, map_save.cpp, map_compare.cpp) and share one SQLite library. That gives gear compare totals, the stat
  preview and save on demand.
- The handheld UI: mobile HUD, glass sheets, touch sizing, console scheme and menus, and the
  Automatic/Touch/Controller input switching (`nostalre_client::platform::handheld()`).
- Touch: the touchscreen reaches the client as winit touch, so the touch HUD, taps, the stick and long-press work.
- Controller: gilrs feeds the same pad seam as iOS's GCController. Steam Input's virtual pad (28de:11ff) is
  preferred, the raw Deck device (28de:1205) is never read, and Steam's `SDL_GAMECONTROLLER_IGNORE_DEVICES` is
  honoured. Rumble goes through gilrs force feedback.
- Saves: the map server autosaves every 60 s. The host also saves on Exit Game, on window close and on
  SIGTERM/SIGINT/SIGHUP (Steam's Exit game). Before sleep it saves through a logind PrepareForSleep delay inhibitor.
- Export/Import save: Settings > Gameplay > Save data, or `launch.sh export` and `launch.sh import <file>`. A save
  copied from any other PlayRO platform plays here.

## Build (on the Deck)

Prerequisites on the Deck: a distrobox named `nostalre-sniper` from the Steam Runtime sniper SDK image
(`registry.gitlab.steamos.cloud/steamrt/sniper/sdk`), with cmake, a C++17 compiler and sqlite3 inside it. Rust is
installed by rustup into `~/nostalre/rust` on first use; nothing touches the SteamOS root.

```sh
git clone <this repository> ~/playro && cd ~/playro
deck/build-deck.sh all        # servers (~3 min), host (~6 min cold), install into ~/nostalre/app
mkdir -p ~/nostalre/game      # your game files: data/README.md (data.grf, official_data.grf, DATA.INI, BGM/, System/, data/)
ln -sf ~/playro/deck/launch.sh ~/nostalre/launch.sh
~/nostalre/launch.sh          # play; add it to Steam as a non-Steam game
```

The English text: run `ios/scripts/build-english.sh` (on any machine) and copy `build/english/game-data/data` into
`~/nostalre/game/data`.

## Layout on the Deck

```
~/nostalre/
  launch.sh          exec app/bin/nostalre-deck (play | export [file] | import <file>)
  build/             servers (cmake), cargo target, staged server data
  app/               the install: bin/nostalre-deck, bin/hud/ (HUD art), lib/libnostalre-{login,char,map,sqlite}.so,
                     server/{conf,db,npc,ragnarok.db}, extra-data/
  game/              data.grf, official_data.grf, DATA.INI, System/, BGM/, data/
  rust/              the Rust toolchain
~/.local/share/nostalRE/   config.json, host-state.json, save/ragnarok.db (+ before-import-* copies), logs/, env.txt
~/nostalRE-saves/          exports
```

`build-deck.sh` runs the builds in the distrobox (glibc 2.31), so the binaries run on SteamOS with nothing installed
on the root. `servers/build-servers.sh` builds every object with -fPIC; `POSITION_INDEPENDENT_CODE` stays OFF
because ON adds -fPIE after it. rAthena's `libsqlite3r.a` is swapped for the shared library, and PCRE stays off.

## Environment (`~/.local/share/nostalRE/env.txt` or the shell)

- `NOSTALRE_X11=1` (launch.sh): run under Xwayland.
- `NOSTALRE_HANDHELD=0`: the desktop UI.
- `NOSTALRE_NO_SOLO=1`: show the login screen.
- `NOSTALRE_GAME`, `NOSTALRE_WINDOWED=1`, `NOSTALRE_UI_SCALE` (default 100%), `NOSTALRE_PIXELS_PER_POINT`,
  `NOSTALRE_STEAM_KEYBOARD=0`, `NOSTALRE_STDIO=1` (stdout not redirected).

Started outside Steam in Desktop Mode, Steam keeps its Desktop controller layout and the controls never reach the
game's pad; play it from the Steam library. To test with a virtual pad while Steam is running, add
`SDL_GAMECONTROLLER_IGNORE_DEVICES=0x28de/0x11ff`.

## Known gaps

- No cursor for the trackpad: the handheld profile hides the drawn cursor, as iOS does.
- Game Mode touch: if touch arrives as a mouse there, set the shortcut's touchscreen mode to native.
- The back buttons (L4/R4/L5/R5) have no mapping; a Steam Input layout can bind them.
