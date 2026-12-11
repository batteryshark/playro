# PlayRO for iOS

One app process runs rAthena's login/char/map servers and the nostalRE client. iOS gives an app no child
processes, so each server is a dynamic framework with its own hidden copy of rAthena's globals, run on its own thread
inside the app. The iOS host is also the shared core of every other host: mac/, windows/, linux/, android/ and deck/
include its portable modules (account, chars, compare, query, save_data, cloud_save, ...).

Build steps: BUILDING.md "iOS".

A fresh install needs nothing but the game folder: on first launch the app makes its player account
(`player` / `ragnarokoffline`, GM 99) in its database, starts the servers, makes the first character `Player`
through the char server and enters the map. Later launches log in to character select. `NOSTALRE_DEFAULT_CHAR=0`
(Documents/env.txt) leaves the first character to the game's New Character window.

## Pieces

- `servers/entry.cpp`, `servers/entry_main.c`: each server framework's exported symbols:
  `nostalre_<login|char|map>_main(argc, argv, log_path)`, `_shutdown()`, `_running()`.
- `servers/map_save.cpp` (NostalreMap only, compiled with the map server's own CMake flags):
  `nostalre_map_save_all()` / `nostalre_map_saved()`: the host asks, the map server's thread saves every online
  character (`chrif_save`) on its next loop turn (`ra_embedded_tick`).
- `scripts/build-servers.sh`: upstream CMake for iOS (`-DRA_EMBEDDED -fvisibility=hidden`), then relinks each
  server's objects + static libraries into a framework with an exported-symbols list. SQLite is a separate shared
  framework (RASQLite) because all three servers open the same WAL database, and two SQLite copies in one process
  break each other's POSIX locks.
- `host/`: the app executable (Rust): container setup, servers in order (login 6900 → char 6121 → map 5121; ready =
  map log says "connected to char-server"), then `nostalre_client::run` on the main thread.
  - `account.rs`: the player account (SQLite C API of RASQLite, before the servers start); character count (read only)
  - `chars.rs`: the first character through the login/char servers' protocol
  - `screen.rs`: the UI scale (below)
  - `lifecycle.rs`: on `UIApplicationDidEnterBackground`, a UIKit background task in which the map server saves
  - `main.rs` `loose_files`: the game folder's `data/` mirrored under CP949-decoded names (Android's
    NativeGame.looseFiles) as config `data_dir`; names composed (NFC) first (`ios/loose-names`, its own crate with
    unit tests: devicectl stores them decomposed)
- `host/compat/ios_c_compat.h`: forced into cc-built C (Lua 5.1's `os.execute` calls `system()`, unavailable on iOS).
- `scripts/english-import.py`: runs the nostalRE launcher's `scripts/import-english.py` unchanged (fetched pinned by
  `build-english.sh`) on Pythons whose tarfile has no extraction filters (the "data" filter's checks done by hand);
  `build-english.sh` builds `luac5.1` from Lua 5.1.5 (lua.org, sha256 pinned) for `iteminfo_en.lub`.
- `scripts/upscale-icon.swift`: the app icon, `assets/app-icon-source.png` (unchanged) to 1024x1024 nearest-neighbour;
  `package.sh` compiles it with `actool` into Assets.car and merges its Info.plist keys.

## Server data (ios/server-data)

`ios/server-data/` is copied into the bundle's `server/` by package.sh, and its npc files are loaded through
`conf/import/map_conf.txt`. Upstream's files stay unchanged. `NOSTALRE_UPSTREAM_SERVER_DATA=1 package.sh` leaves it
out so the result can be compared with upstream.

- `npc/custom/nostalre-ios/academy_fields.txt`: monsters for prt_fild08a, prt_fild08b, prt_fild08c and prt_fild08d.
  New characters start in izlude_a to izlude_d, whose west exit leads into these fields. Their only spawns are in
  npc/re/mobs/academy.txt, which scripts_monsters.conf leaves commented out, so the fields were empty. That file's
  other maps (prt_fild08, new_1-3, treasure_n1, treasure_n2) are already spawned by loaded files, so they are left
  out. `ios/scripts/check-spawns.py` lists each map's loaded spawns and which maps the warps reach.
- `npc/custom/nostalre-ios/izlude_copies_npcs.txt` (d10): regular Izlude's NPCs that izlude_a to izlude_d lack.
  Each is a `duplicate()` of the original at the same cell; `ios/scripts/map-cells.py` shows the copies' cells are
  Izlude's. It is loaded from the bundle's `npc/scripts_custom.conf`, the last file read; map_conf.txt's npc files
  are read before upstream's, before the originals exist. The cloaked Jerrymon and Black Shadow get copies of the
  touch areas that reveal them. Mercenary Switch, Mysterious Creature and Shorty are not copied; the file's header
  says why.
- Client (iOS): cloaked NPCs get no name label and are never Talk's target.

## Handheld behaviour (iOS)

- Talk shows only with an NPC within 5 cells (upstream: 15, rAthena's whole answer square, so nearly always in a
  town) and talks to the nearest within 5. Trace: "Talk shown/hidden (nearest NPC N cells)".
- Background save: the host asks on UIApplicationWillResignActive and again on DidEnterBackground (UIKit
  background task; its id, request → sent → done times and any expiry logged); the map server's loop turns at
  least every 100 ms (a timer from map_save.cpp), so a request is carried out within that.
- Keyboard: put away (✓, Return, a tap elsewhere), it stays down for that input until the input itself is tapped,
  even when a dialog gives its input the focus every frame (the shop's amount popup). Return confirms; ✓ only puts
  it away (as in the chat, where ✓ must not send).
- A finger held still 0.4 s on the UI is a right click: item info in the shop, inventory, storage.
- Names a hover would show are shown for NPCs within 8 cells and the attacked monster (and ground items within 6;
  untested, as this fork puts drops straight in the inventory); their names are asked of the server as a hover
  does.
- Pinch: two fingers on the world zoom as the wheel does; a second world finger calls off the first's tap, turn or
  held walk; a finger on the stick is never part of a pinch. The touch controls never take the mouse on iOS.

## Touch and keyboard (iOS only)

- Finger on the world: a tap is a click (walk, attack, talk, pick up); a drag past 30 px (10 pt) turns the camera
  (the desktop's right-drag); held still 350 ms it is the left button held. On a window or HUD control: as before.
- No cursor sprite on iOS.
- No keyboard during the automatic login (its id field has the focus, but the host's account fills it).
- On-screen keyboard while a text field has the focus. It goes away with its bar's Done (or iOS hiding it), Return,
  or a tap anywhere off the field; the bar shows the text being typed (the field can be under the keyboard). A tap
  on the chat opens its line.

## App container

- `Documents/nostalRE/`: game folder (data.grf, official_data.grf, DATA.INI, System/, BGM/, optional data/ with
  the English loose files), via Finder file sharing or devicectl
- `Documents/nostalRE-logs/`: client.log, login-server.log, char-server.log, map-server.log, stdio.log (previous
  launch as *.prev.log)
- `Documents/env.txt`: optional KEY=VALUE environment (RUST_LOG, NOSTALRE_SCRIPT, NOSTALRE_UI_SCALE, ...)
- `Library/Application Support/nostalRE/`: working directory: config.json, host-state.json, conf/db/npc (symlinks
  into the bundle's `server/`, re-made each launch), save/ragnarok.db, loose-data/ (the data/ mirror), log/, solo.json (optional: an automatic login with a character)

## Patches in client/ and server/

- server `src/common/core.cpp/.hpp`: `RA_EMBEDDED` skips `signals_init()` and calls `ra_embedded_tick` after each
  main-loop turn (the map server's save on request).
- server `src/common/showmsg.cpp/.hpp`: `RA_EMBEDDED` adds `ra_embedded_log`, the per-server log file.
- client `lib/ui-core`: no arboard (clipboard) on iOS; `frame.rs` exposes the keyboard owner's field
  (`keyboard_field_of`) and `drop_focus`.
- client `vendor/winit` iOS: UIScene lifecycle (`scene.rs` new; iOS 27 traps apps that do not adopt scenes); the view
  keeps clear of the left/right safe-area insets (touches in view coordinates); keyboard traits (no autocorrect or
  capitals), the keyboard bar (text + Done), `resignFirstResponder` → `Ime::Disabled`, `WindowExtIOS::set_keyboard_preview`.
- client `client/src`: iOS on-screen keyboard (`input/ios_keyboard.rs` new, `main.rs`), touch drag-rotate
  (`input/touch.rs`, `drag_rotates` on iOS only), no cursor sprite (`sprite/cursor.rs`), chat opens on a tap
  (`ui/in_game.rs`, `chat_window.rs` `tap_to_type`), surface/scale and art counts logged on iOS,
  `script.rs` (NOSTALRE_SCRIPT_EARLY; synthetic `touch`/`swipe`/`ime_dismiss` steps).
- client `lib/ui-component` `graphic_options.rs`: the UI scale steps on iOS (100-300%).
- client `lib/renderer` `texture.rs`: counts of textures loaded/failed (`texture_counts`).
