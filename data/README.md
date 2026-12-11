# data/: your own game files

PlayRO ships no Ragnarok Online game data. You supply it from your own copy of the kRO client, and nothing you put
in this folder is ever committed (`.gitignore` keeps everything here but this README).

The build scripts read this folder (`ios/scripts/common.sh`: `NOSTALRE_ASSETS` points at another folder laid out
the same way, `NOSTALRE_GAME_SRC` at another client folder):

```
data/
  client/               your kRO client folder (required)
    data.grf            kRO's 2025-07-16 Renewal client archive (required)
    official_data.grf   ROenglishRE's "custom officials" archive (required in practice)
    DATA.INI            optional: the archives to read, in order
    BGM/                optional: the music
    System/             recommended: kRO's System folder (title cards, pop-ups, damage skins)
    data/               optional: loose files that override the archives
  era-maps/             optional: the era towns' maps (below)
    data/
```

## 1. The kRO client (`data/client`)

| File | Needed? | Without it |
| --- | --- | --- |
| `data.grf` from kRO's 2025-07-16 full client | Required | Nothing runs. The servers and the client speak that client's packet version (20250716); older or encrypted archives do not work, newer ones are untested |
| `official_data.grf` | Required in practice | About 400 monsters, NPCs and items the servers use are invisible |
| `System/`, `data/` | Recommended | No map title cards, special pop-ups, title names or damage skins |
| `BGM/` | Optional | No music |
| `DATA.INI` | Optional | The game reads `data.grf`, then `official_data.grf` |

Where to get them:

- **data.grf, System/, BGM/, DATA.INI**: kRO's 2025-07-16 client. The [WARP0716](https://github.com/CrazyBebop/WARP0716)
  project's *Getting the Client* section describes how to fetch it with its WARPGATE downloader. Copy the whole
  client folder into `data/client`. Its `.exe` and `.dll` files are not needed.
- **official_data.grf**: from ROenglishRE's
  [custom officials](https://llchrisll.github.io/ROTPDocs/misc/custom_officials/) page. Put it in `data/client`, next
  to `data.grf`.

`DATA.INI` (if present) lists the archives the game reads, in order (the first one holding a file wins). The apps add
`official_data.grf` when the folder has it but `DATA.INI` does not name it.

## 2. English text (built, not copied)

kRO's text is Korean. `ios/scripts/build-english.sh` makes the English layer once, into `build/english/game-data/data`:
it fetches the [ROenglishRE](https://github.com/llchrisll/ROenglishRE) translation by llchrisll (a sparse clone,
about 100 MB), the nostalRE launcher's `import-english.py` (pinned and checksummed), and builds `luac5.1` from Lua 5.1.5
(pinned and checksummed). It needs network, `git`, `curl`, a C compiler and Python 3 with PyYAML
(`pip3 install pyyaml`).

Every platform's package step picks `build/english/game-data/data` up when it exists and links it after the game
folder's own `data/` (iOS and the native Deck host are the exceptions: copy it into the device's game folder's `data/`;
`ios/scripts/run-device.sh english` does it for an iPhone). Without
it the game shows Korean names. The translation is never committed.

Optional: an official kRO install's `System/itemInfo_true.lub`, renamed to
`data/client/data/luafiles514/lua files/datainfo/iteminfo_true.lub`, gives item looks from kRO's own table.

## 3. Era maps (`data/era-maps`, optional)

Server Settings › Era can swap some towns for older versions of themselves (Classic Payon, Ruined Morroc, Classic
Izlude and Alberta, the Christmas towns). The server side (map cells, warps, NPCs) is in this repository; the maps
themselves are Gravity's and are not. Without them, leave the era settings on "Current": an era town without its map
shows nothing.

To use them, put these files from your own copies under `data/era-maps/data/` (the same names and folders as inside a
GRF; the build merges them into each app's `extra-data/data`):

| Era | Files | Source |
| --- | --- | --- |
| Classic Payon | `payo2.{gat,gnd,rsw}`, `pa2_in01.{gat,gnd,rsw}`, `texture/유저인터페이스/map/payo2.bmp` (its minimap) | the rathena.org release "Old Payon 1.0" |
| Ruined Morroc | `morocc_fut.{gat,gnd,rsw}` (iRO's Episode 12 `morocc.*`, renamed, with the `.rsw`'s gnd/gat names patched to `morocc_fut`), `texture/유저인터페이스/map/morocc_fut.bmp` | iRO's December 2008 Episode 12 patch |
| Classic Izlude, Classic Alberta | `izlude_old.*`, `alberta_old.*` (+ minimaps) | iRO's December 2008 client (`izlude`, `alberta`, renamed) |
| Christmas towns | `prt_xmas.*`, `prt_chxmas.*`, `alb_xmas.*`, `alde_xmas.*`, `gef_xmas.*` (+ minimaps), `sprite/이팩트/ef_snow.{spr,act}` | iRO's December 2008 Christmas patch |

The table rows that name these maps, their music, fog and indoor camera are PlayRO's own and are already in
`ios/assets/extra-data/data/playro/`.

## Per platform: where the game files go on the device

The builds never put the 4.8 GB of game files inside an app. Each app looks for them in its own place:

| Platform | Game folder |
| --- | --- |
| Mac | `~/Library/Application Support/nostalRE/game`; the first launch fills it with APFS clones of `data/client` (the path is baked in by `mac/build.sh`), or run `mac/build.sh game` |
| iOS | the app's `Documents/nostalRE` (Finder › the iPhone › Files › PlayRO, or `ios/scripts/run-device.sh game`) |
| Windows | beside `PlayRO.exe`, or a folder the app asks for once (it remembers it) |
| Linux / Steam Deck (AppImage) | `~/Games/PlayRO` (or `~/PlayRO`, or beside the AppImage) |
| Steam Deck (native host) | `~/nostalre/game` |
| Android | `Download/PlayRO` (the app asks for All files access), or `Android/data/<package>/files/game` (`android/push-game.sh` copies it over adb) |

`ios/scripts/build/gamedata.py make` packs `data/client` into one `PlayRO-gamedata-g<N>.zip` (a `PlayRO/` folder with a
`DATA-VERSION` file), convenient for Windows, Android and Linux: extract it where the table says.
