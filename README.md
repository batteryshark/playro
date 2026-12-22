# PlayRO

**Ragnarok Online (Renewal) as a single-player game, on iPhone, Mac, Windows, Linux, Steam Deck and Android.**

A full rAthena server runs inside the app, next to a modern Rust/wgpu client. There are no servers to log into, no
lag and no other players, so all of Rune-Midgard is yours. Almost every window, control and system has been rebuilt
for touch screens, controllers, and mouse and keyboard, with a lot of quality-of-life help aimed at a solo player.

![Prontera on touch](docs/screenshots/touch-town.jpg)

> PlayRO ships **no game data**. You bring your own Ragnarok Online client files, drop them into `data/`, and build
> for the platform you want. See [data/README.md](data/README.md) and [BUILDING.md](BUILDING.md).

## A look around

| | |
|---|---|
| ![Touch combat](docs/screenshots/touch-combat.jpg) | ![Controller HUD](docs/screenshots/controller-hud.jpg) |
| **Touch:** a stick, one big Attack button with skills in an arc, a target frame that shows your matchup | **Console view:** Diablo-style HP/SP globes, a hotbar with pad glyphs, soft-targeting with LB/RB |
| ![Quick menu](docs/screenshots/touch-quick-menu.jpg) | ![Boss arrives](docs/screenshots/boss-arrives.jpg) |
| **Quick menu:** tap your portrait for a radial menu of everything | **Boss warnings:** arrival banners, named dangerous casts, and marked ground |
| ![Gear compare](docs/screenshots/gear-compare.jpg) | ![Shop](docs/screenshots/shop.jpg) |
| **Gear:** a paper doll, and every item compared with what you wear (▲/▼) | **Shops:** a basket, item art and descriptions, "Sell junk" |
| ![Journal](docs/screenshots/journal.jpg) | ![World map](docs/screenshots/world-map.jpg) |
| **The Journal:** 129 achievements, a bestiary, a card album, lifetime stats | **World map:** stitched field maps, pins, search, and "take me there" routing |
| ![Server Settings](docs/screenshots/server-settings.jpg) | |
| **Server Settings NPC:** EXP and drop rates, death penalty, MVP difficulty, solo rules, applied with no restart | |

### Look it up without leaving the game

| | |
|---|---|
| ![Bestiary drops](docs/screenshots/bestiary-drops.jpg) | ![Drop lookup](docs/screenshots/drop-lookup.jpg) |
| **Bestiary:** every monster you've met, with its stats, element, race and size, and its drops at *your* server's rates | **Drop lookup:** who drops an item or card, the likeliest first, the maps they spawn on, and "Route here" to walk you there |

No wiki in another window, and no database site to alt-tab to. The Journal knows the monsters, drops and spawns of
the world you're actually playing, rates and all. Anything you haven't found yet stays a "???" unless you turn on
Spoilers. "Where it drops" on any item in your bag, storage or a shop opens straight to its lookup.

### Hold it upright: a DS-style split

| | |
|---|---|
| ![Upright town](docs/screenshots/upright-town.jpg) | ![Upright boss](docs/screenshots/upright-boss.jpg) |

On a phone held upright, the world sits on top and a control deck sits below (stick, HP/SP, two hotbar rows, the
menus). Turn it sideways and you're back in landscape, with nothing lost.

## Highlights

### Play anywhere
- **Six platforms from one codebase:** iOS, macOS, Windows, Linux (AppImage), Steam Deck (Game Mode, with its own
  artwork) and Android.
- **Three first-class inputs:**
  - **Touch:** a virtual stick, drag to turn the camera, pinch to zoom, long-press for details.
  - **Controller:** Xbox, PlayStation, 8BitDo and the Deck's own, with every window driven by the pad.
  - **Mouse and keyboard:** a key bar with F1–F9 and 1–9.
- **Input that follows you:** touch the screen, press a button or move the mouse, and the HUD follows. It can also be
  locked to one input.
- **Interface New or Classic:** the rebuilt glass interface, or the original windows, switchable in Settings.
- **TV out on iPhone:** a console-style HUD at the TV's own resolution, with the phone as a gamepad, a status screen,
  or dark.
- **Frame rate:** 120 Hz on ProMotion iPhones, and "Max" on any high-refresh monitor.
- **Saves:**
  - It saves itself constantly and resumes straight into your character.
  - Saves can be exported and imported.
  - An optional self-hosted cloud save keeps one character across devices.

### Built for solo play
- **Server Settings NPC:** base, job and quest EXP; drop rates by kind (cards and MVP drops included); the death
  penalty. All are set from 0.5x to 100x and applied live, with no restart.
- **MVP difficulty:**
  - **Original:** the stock fights.
  - **Story:** every MVP is rescaled so you can solo it with your character, keeping its real skills and summons.
    If you fall, you get back up next to it.
  - **Heroic:** the same rescaled fights, with one life.
- **Solo party content:** Endless Tower, Sealed Shrine, Nidhogg's Nest and other "party of 2+" instances let a
  party of one in.
- **Free help in town:** free mercenaries on a 14-day contract, free stat and skill resets, a card remover that never
  breaks anything, and an optional instant Job Master.
- **Unlock warper and healer:** free warps to every place you've visited (Recent, Favourites, Towns, Fields,
  Dungeons), with a free heal and buffs beside each warper.
- **The Keeper of Ages:** switch towns to earlier eras, such as Classic Payon, Classic Izlude, Ruined Morroc and the
  Christmas towns. You need the old maps from your own data.
- **The Satan Morroc storyline, solo**, tuned as a battle of attrition you can win alone.
- **GM tools:**
  - The solo account is a GM, so rAthena's `@` commands work in chat.
  - The warper's **More** menu reaches Server Settings, the Keeper of Ages and "unlock every place".
  - The Server Rules page lets you edit every rule by tap.

### Quality of life
- **Gear compare everywhere:** in your bag, in shops, in storage and from the pickup feed. It shows ▲/▼ differences
  and your exact new ATK, MATK and DEF totals, worked out by the server.
- **Stat and skill preview:** see what +1 STR or the next skill level would do before you spend the point.
- **Gear sets:** up to five named loadouts, swapped with one press.
- **Bag and storage tools:** inventory and storage filters, sorting and favourites; junk marking with "Sell junk";
  "Identify all".
- **Loot you can't miss:** drops glow by rarity, and cards get a light beam.
- **Quest tracker:** shows the next step and where it is, and walks you there across maps, through portals and
  warpers.
- **More quests in the log:** about 80 classic headgear quests appear in the quest log.
- **Combat feel:** hit-stop on crits, optional screen shake, haptics and rumble.
- **Target frame:** your element matchup against the target ("Fire ▲ 150%").
- **Accessibility:** text sizes up to Huge, colour-blind palettes, remappable controller buttons, and big touch
  targets everywhere.
- **Optional "Looks":** torch light, soft shadows, bloom and smoother sprite edges. Off keeps the classic look.

The full list is in [docs/FEATURES.md](docs/FEATURES.md).

## Changes in MyPlayRo

This fork builds on upstream PlayRO with native Windows/Android build support and several gameplay, UI, and server fixes:

### Native Windows & Android Builds
- **MSYS2 / MinGW-w64 Windows build:** Added `windows/build-win.sh` and `windows/servers/build-servers-win.sh` to compile the server DLLs (`libnostalre-sqlite`, `libnostalre-login`, `libnostalre-char`, `libnostalre-map`), `PlayRO.exe`, and `PlayRO-windows.zip` natively on Windows.
- **MinGW compatibility fixes:** Added `ra_embedded_log` support for embedded Windows builds (`server/src/common/showmsg.cpp`), replaced MSVC SEH blocks with RAII cleanup (`server/src/common/winapi.cpp`), and added `-DRA_SQLITE` for map helper units.
- **Pure-Python Windows icon fallback:** `windows/build-win.sh` uses Pillow (`LANCZOS`) when installed and falls back to an area-averaged PNG resizer with premultiplied alpha when Pillow is absent (unused nearest-neighbor helper removed).
- **Android on Windows (MSYS2 + JDK 21):** Updated `android/env.sh`, `android/servers/build-servers.sh`, and `android/build.sh` with POSIX path conversion (`cygpath`), Windows NDK 27+ LLVM toolchain detection, portable response-file linking, Python `zipfile` packaging, and pure-Python icon resizing.
- **R8 / JDK 21 compatibility:** Replaced anonymous inner classes in `android/app/java/com/batteryshark/playro/PlayROActivity.java` with method references/lambdas to avoid R8 `NullPointerException` failures under JDK 21.
- **Packaging fix:** Changed `npc/` copy to `npc/.` in `windows/build-win.sh` and `android/build.sh` to prevent duplicated `npc/npc/` folders on MINGW64.

### Gameplay, UI & Server Fixes
- **4th class max Base Level up to 999:** Raised `MAX_LEVEL` to `999` (`server/src/map/map.hpp`), added configurable `fourth_max_base_level` (`server/src/map/battle.hpp`, `battle.cpp`, `pc.cpp`), extended `server/db/re/job_exp.yml` (Lv 200–999), and added `750` and `999` steps in the Server Rules UI (`client/lib/ui-component/src/game/server_rules_window.rs`). Job level cap is unchanged.
- **Character deletion birthdate bypass (local play):** Bypassed birthdate mismatch blocking in `server/src/char/char_clif.cpp` for local `CHAR_DEL_BIRTHDATE` deletion.
- **Frame rate cap & Android rotation:** Added a `24 (battery)` frame-rate cap option on Windows and Android (`client/lib/ui-component/src/menu/settings.rs`, `client/client/src/main.rs`, `config.rs`) and changed Android orientation from `sensorLandscape` to `fullUser` (`android/app/AndroidManifest.xml`).
- **Portrait minimap & rounded corners:** Added `rounded_quad_vertices_uv` (`8.0` px radius) in `client/lib/ui-component/src/game/minimap_window.rs` and a collapsible `portrait_map_compact` mode in `client/lib/ui-component/src/hud/mod.rs` (cycles Large → Compact → Closed; medallion reopens Large).
- **Portrait top menu tabs:** Disabled dynamic icon toggling (`let icons = false;`) in `client/lib/ui-component/src/menu/glass_menu.rs` to stop tab layout shifts on touch.
- **Gamepad navigation:** Added selection and action handling in `quest_window.rs` and `step_id_list` support across Bestiary, Cards, and Items in `client/lib/ui-component/src/game/journal_window.rs`.
- **NPC `"Busy"` dialog lock fix:** Added `GameEvent::NpcDialogClose` (`client/client/src/events/mod.rs`) and immediate `build_npc_close_packet` handling (`client/client/src/events/chat.rs`) so closing dialogs clears `"Busy"` locks cleanly; fixed empty menu entries in `kafra_porter.txt`.
- **Seamless HD water shader:** Added `noised_periodic` tileable noise and tuned wave/specular brightness in `client/lib/renderer/src/shaders/water_hd.wgsl`.

## Building

The short version, on an Apple-silicon Mac with your game files in `data/client`:

```bash
ios/scripts/build-english.sh   # once: the English text layer
mac/build.sh                   # or windows/build.sh, linux/build.sh, android/build.sh
```

[BUILDING.md](BUILDING.md) has each platform's prerequisites and steps. It covers iOS signing with your own team,
the Windows cross-compile, the Linux AppImage in Docker, Android, and the Steam Deck. It also says what is and isn't
scripted.

## Credits and licences

PlayRO stands on other people's work:

- **The client:** [nostalRE](https://github.com/si-klyde/nostalre) by si-klyde, derived from
  [nostalro-client](https://github.com/nmeylan/nostalro-client) and [rust-ro](https://github.com/nmeylan/rust-ro) by
  Nicolas Meylan, with parts following [Korangar](https://github.com/vE5li/korangar). Apache-2.0; see
  `client/NOTICE`.
- **The server:** [rAthena](https://github.com/rathena/rathena), through si-klyde's
  [rathena-nostalre](https://github.com/si-klyde/rathena-nostalre). GPL-3.0.
- **The hosts and tools in this repo:** GPL-3.0-or-later, since every app is a combined work with rAthena.

[NOTICE](NOTICE) has the details.

Ragnarok Online is a trademark of Gravity Co., Ltd. PlayRO is an unofficial fan project, not affiliated with or
endorsed by Gravity, and it includes none of Gravity's game files.
