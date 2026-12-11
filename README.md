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
