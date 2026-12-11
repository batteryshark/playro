# PlayRO on macOS (Apple Silicon)

A native Mac app that plays like the iOS app and the Steam Deck build.

- **No login.** The host creates the same `player` / `ragnarokoffline` account (GM 99) as iOS and the Deck and logs
  in. Unlike iOS and the Deck it makes no placeholder character: a fresh save lands on character select, where New
  Character makes the first one (`NOSTALRE_DEFAULT_CHAR=1` restores the auto-made `Player`). Later launches land on
  character select.
- **rAthena runs in-process.** login, char and map are arm64 dylibs with the iOS embedding (RA_EMBEDDED, entry.cpp,
  map_save.cpp, map_compare.cpp) and share one SQLite dylib. That gives gear compare totals, the target matchup card,
  the stat preview, auto-loot and save on demand. Mach-O's two-level namespace keeps each server's globals apart.
  Ports are **26900/26121/25121**, not 6900/6121/5121, so the app can run beside the iOS simulator app.
- **The iOS UI.** `platform::set_handheld(true)` turns on the mobile HUD, glass sheets, touch sizing, the console
  scheme and the Automatic/Touch/Controller switching.
- **Mouse = finger.** A left press, drag and release reach the game as one winit touch (`host/src/touch.rs`). So the
  touch HUD stick, the buttons, the rail, taps on the world, drag-to-turn and long-press all work with the mouse.
  Hover, right button and wheel stay mouse. The RO cursor is drawn. `NOSTALRE_MOUSE_TOUCH=0` gives a plain mouse.
- **Keyboard** works as on the desktop: Enter opens chat, typing, GM commands.
- **Controllers** come through gilrs (IOKit HID): Xbox, PlayStation, 8BitDo/MFi. The pad used last is read. Any pad
  input switches to controller mode and the toolbar HUD; a mouse press switches back to touch. Rumble goes through
  gilrs force feedback where the pad offers it.
- **English text:** the app carries the English translation's loose data/ files
  (`Contents/Resources/english/data`, from `ios/scripts/build-english.sh`, the files iOS and the Deck put in their
  game folder's data/). The host links them after the game folder's own data/, so map, item, NPC and skill names,
  the pickup feed and the compare tooltip read in English. `mac/build.sh package` warns when the import is missing.
- **Window:** resizable, 1920x1080 points the first time (smaller on a small screen); the game keeps the size it was
  left at. Settings › Display › Full screen fills the screen. UI scale follows the window: on every resize and full
  screen change the host picks, as the handheld builds do for their screen, the largest desktop step (75-200%) that
  leaves the HUD 1100x580 units of the surface's pixels (Retina counts 2x). Once the player sets Interface scale by hand, it stays put.
- **Saves:** `~/Library/Application Support/nostalRE/save/ragnarok.db`. Settings › Gameplay › Export save writes a
  consistent copy to `~/nostalRE-saves` and shows it in Finder. Import save opens a file dialog, the confirm sheet
  follows, and the save goes in at the next launch (the old one is kept beside it). A save from the phone or the
  Deck plays here (same account).
- **Saving on the way out:** Exit Game, closing the window, Cmd+Q and SIGTERM/SIGINT/SIGHUP all save, then stop
  map, char and login in order, then end the process with `_exit`. Plain `exit()` would run the server dylibs' C++
  destructors and the main thread's thread-local teardown while other threads still run; that caused crashes on quit. Cmd+Q cancels AppKit's terminate (an `applicationShouldTerminate:` added to
  winit's delegate) and closes the window, so it takes the window-close path. The map server autosaves every 60 s.
- **Photo mode** writes to `~/Pictures/PlayRO`.

## Build and run

```sh
mac/build.sh            # servers (~1 min) + host (cargo, ~6 min cold) + package -> build/mac/PlayRO.app
mac/build.sh install    # copies it to ~/Applications/PlayRO.app; open it from Finder or Launchpad
# NOSTALRE_MAC_APP_OUT=<path>/PlayRO.app packages and installs from another place
mac/build.sh game       # optional: the game folder now (the app does it on first launch too)
```

- Game files: `~/Library/Application Support/nostalRE/game` holds APFS clones (`cp -c`: no disk space used, the
  originals only read) of the project's `data/client` (data.grf, official_data.grf, DATA.INI, BGM, System, data; mac/build.sh bakes that
  path in at build time). Set `NOSTALRE_GAME_SRC` for another source, or `NOSTALRE_GAME` to use a folder in place.
- Run the app from `~/Applications`, not from `build/mac`. An app Finder starts that reads files inside a
  TCC-guarded folder (`~/Downloads`, `~/Documents`) gets macOS's "access files" prompt.
- Signing: ad hoc by default. `NOSTALRE_MAC_SIGN="Apple Development: …" mac/build.sh package` signs with a keychain
  identity instead. A locally built app carries no quarantine flag, so Gatekeeper lets it open.
- Bundle: `Contents/MacOS/PlayRO` (+ `hud` → `../Resources/hud`, the iOS HUD art), `Contents/Frameworks/libnostalre-
  {login,char,map,sqlite}.dylib`, `Contents/Resources/server` (conf/db/npc with ios/server-data appended, the Mac's
  ports and 60 s autosave, an empty ragnarok.db), `PlayRO.icns` (the iOS icon).
- Intermediates live in `build/mac` (servers/, cargo/, server-data/, icon/). Logs go to
  `<support>/logs/{client,login-server,char-server,map-server,stdio}.log`, with the previous launch kept as `*.prev.log`.

## Environment (or `<support>/env.txt`)

`NOSTALRE_SUPPORT` (another save/support folder), `NOSTALRE_GAME`, `NOSTALRE_GAME_SRC`, `NOSTALRE_SAVES` (export
folder), `NOSTALRE_MUTE=1`, `NOSTALRE_FULLSCREEN=1`, `NOSTALRE_WINDOWED=1`, `NOSTALRE_WINDOW=WxH`,
`NOSTALRE_UI_SCALE`, `NOSTALRE_HANDHELD=0` (desktop UI), `NOSTALRE_NO_SOLO=1` (login screen), `NOSTALRE_MOUSE_TOUCH=0`,
`NOSTALRE_PIXELS_PER_POINT`, `NOSTALRE_STDIO=1`. With `open`, pass them as `open -n --env K=V ~/Applications/PlayRO.app`.

## Shared files touched (minimal, macOS-gated)

- `client/client/src/main.rs`:
  - `set_event_filter` plus its call at the top of `window_event`, `#[cfg(target_os = "macos")]`, only for real
    events (`synthetic_input == 0`);
  - real-mouse detection treats macOS's dummy device id as a real mouse, and a touch does not hide the drawn cursor on
    macOS (winit gives every macOS device `DeviceId::dummy()`).
- `client/lib/resources/src/platform.rs`: `set_auto_ui_scale` / `auto_ui_scale`, a host hook (unset on
  iOS and the Deck).
- `client/client/src/input/window_events.rs`: `handle_resize` asks that hook and applies a new scale
  (renderer, UI context, config), then refreshes an open Settings.
- `client/client/src/events/config.rs`: `refresh_menu_settings()`, so an open Settings shows the new scale
  and its next change does not send the old one back.
- `client/lib/ui-component/src/account/char_create_window.rs`: `name_problem` / `failure_reason`, so a refused
  character says why (name under 4 characters, characters outside A-Z, 0-9 and space, name taken); checked before
  sending too. `client/client/src/events/mod.rs` calls it.
- `ios/host/src/chars.rs`: the login/char ports can come from `NOSTALRE_LOGIN_PORT` / `NOSTALRE_CHAR_PORT` (iOS and
  the Deck set neither and keep 6900/6121).
