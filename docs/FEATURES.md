# PlayRO: what it can do

## What it is

PlayRO is Ragnarok Online (Renewal) as a single-player game. A full rAthena server (login, char and map) runs inside
the app, next to a modern Rust/wgpu client, so there are no servers to log into, no lag and no other players: the
whole of Rune-Midgard is yours. The same game and the same save run on an iPhone, a Mac, a Windows PC, a Linux PC, a
Steam Deck and an Android phone. Almost every window, control and system has been rebuilt for touch screens,
controllers and mouse & keyboard, with plenty of quality-of-life help aimed at a solo player.

You bring your own game data (data/README.md); PlayRO ships none.

## Play anywhere

- **iPhone, Mac, Windows, Linux, Steam Deck and Android**: one game, one character format, the same English text
  everywhere. No login screen: it starts and you're in.
  - **Mac** (Apple silicon): a resizable window or full screen; the interface scales to the window.
  - **Windows** (x86_64): a portable folder with `PlayRO.exe`; the app finds the game files beside it or asks for
    the folder once.
  - **Linux and the Steam Deck**: one AppImage (glibc 2.31 or newer, no FUSE 2 needed). On the Deck it uses the
    touchscreen and Steam Input's pad, and saves before sleep.
  - **Android** (arm64, Android 12+): a sideloaded APK; the game files go in `Download/PlayRO`.
  - **iPhone** (iOS 16+): built and signed with your own Apple developer team.
- **Saves are portable**: export a save on one device and import it on another (Settings › Gameplay › Save data).
- **Optional cloud save**: run the small save server in `cloud/` yourself and one save follows you between devices.
  It keeps the last 20 versions for rollback and will not let two devices overwrite each other. Off by default; no
  app carries an address or token.
- **Saves itself constantly**: an autosave every minute, plus a save when you switch away, close the app, quit, or
  the device goes to sleep. A small "Saved" / "Synced" note tells you when it has.
- **Quick resume** on iPhone: if the phone closed the app in the background, the next launch goes straight back into
  your character.
- **Picks up where you left off**: if the connection to the in-app servers ever drops, it reconnects quietly to the
  same character and spot.
- **TV and video glasses** (iPhone): plug into a TV or glasses (or AirPlay to one) and the game draws full screen at
  the TV's own resolution with a console-style HUD; the phone can be a touch gamepad, a status screen, or go dark.
- **Hold the phone upright**: a Nintendo DS-style split, with the world on top and a control deck below (stick,
  HP/SP, hotbar, menus). Turn it sideways and you're back to landscape.
- **Play online** (optional): character select's "Play online" connects to another rAthena server with that server's
  account; "Single player" comes back to your own.

## Controls

### Touch
- **Virtual stick for real movement**: push and the character goes, in all 8 directions, and stops the moment you let
  go. The client moves your character smoothly while the server walks the direction you hold. The classic
  click-to-walk feel is still in Settings.
- **One action button**: it shows what a press does (Attack, Talk or Pick up) for whatever is in reach, with your
  skills and items in an arc around it and a button that jumps to the next monster, nearest first.
- **Drag to turn the camera, pinch to zoom.**
- **A radial menu** that holds the whole menu by touch, with pages and a back button.
- **Long-press anything** (an item, a slot) for its details; hold an empty hotbar slot to put something on it.
- **Emote and sit panel**: big buttons for Sit/Stand and the emotes.

### Controller (Xbox, PlayStation, 8BitDo, the Deck's own)
- **Console controls**: the left stick walks, A attacks or talks to whatever is in front of you, face buttons and the
  right trigger fire skills.
- **Three hotbar sets on the pad**: hold LT for set 2, LT+LB for set 3, and the D-pad for four quick slots.
- **Soft-targeting**: it picks the monster, NPC or item you are facing; LB/RB lock onto the nearest monster and step
  across the screen.
- **Aim ground skills** (Fire Wall, Storm Gust, traps) with a reticle on the right stick.
- **Right stick turns and zooms the camera.** LT + right stick tilts it, R3 resets it.
- **Rumble** for hits, criticals, level-ups and pickups.
- **Every window works with the pad**: shops, storage, dialogs, menus, refine, trade, mail, guild, with a focus frame
  and button hints.

### Mouse & keyboard (computers)
- **A first-class input mode**: the handheld HUD without its touch overlay (no stick or on-screen action buttons),
  driven by the mouse; clicks on the radial menu act as taps, and the mouse wheel scrolls long lists.
- **The key bar**: nine hotbar slots along the bottom with their key labels. F1 to F9 or the number keys 1 to 9 (top
  row or keypad) fire them, F12 turns to the next set, and a click on a slot fires it too.
- **Switch freely**: a mouse move, a click or a key switches to mouse & keyboard, a pad button to controller, a real
  touchscreen to touch.
- **Interface: New or Classic** (Settings › Display › Interface, on computers): New is the handheld interface
  described here; Classic is the client's desktop interface with kRO-style windows. The host reads it at launch.

## Interface

- **A clean HUD**: a glass status card (your character's own head as the portrait, HP/SP with numbers, weight, zeny,
  buffs), a square minimap you can fold away, and slim EXP bars.
- **HP and SP globes** with draining liquid, in controller mode.
- **Glass windows everywhere**: NPC dialogs, shops, inventory, equipment, skills, character, quests, storage,
  refine, trade, party, guild, mail, chat rooms, vending, crafting, pets, homunculus and mercenaries, rebuilt to read
  well on a handheld, in landscape and upright.
- **NPC dialogs** dock at the bottom with big text and big choices. Long lists (a warper's 400+ places) get tabs, an
  A-Z strip and pages.
- **Shops** show the item's picture, its description and a compare against what you're wearing; a basket, "Sell
  junk" and a one-step amount picker.
- **Kafra storage** as a two-pane bag-and-storage window with kinds, sorting and whole-stack moves.
- **Mail works**: send and receive letters with zeny and items.
- **Area banner and fade on every map change**, toasts for level up, quest complete, item stored, saved and synced,
  and "+ Stat points" / "+ Skill points" pills.
- **Item descriptions never say "..."**: when the game data has no text, one is written from the item's real
  stats.
- **Photo mode**: hide the HUD, move the camera freely, and save the shot (Photos on iPhone, a Pictures folder
  elsewhere).

## Finding your way

- **World map**: zoom from the painted continent down to stitched-together field maps, with where you are, towns,
  dungeon entrances, Kafras, warpers, quest markers, your save point and a pin of your own.
- **Search the map**: towns, dungeons, NPCs, or a monster ("poring" finds the nearest fields that have them).
- **"Take me there"**: pick a place on the map or tap the quest tracker, and your character walks there across maps,
  through portals and via Kafras or warpers when that's quicker.
- **Quest tracker** with the next step and where it is; old item quests (around 80 classic headgear quests) show up
  in the quest log with your item counts.
- **Unlock warper**: free warps to every town, field and dungeon floor you have visited, as Recent, Favourites,
  Towns, Fields and Dungeons. Discovering a field adds it.
- **Healer beside every warper**: a free full heal plus Increase AGI and Blessing.
- **Restored warps**: exits kRO's minimaps paint but stock rAthena leaves out are back, and Renewal's closed fields
  (Payon Forest 5 and 11 and others) are open again.

## Built for solo play

- **Server Settings NPC** (in Prontera near the fountain; GMs also reach it from every warper): base/job/quest EXP,
  drop rates by kind (common, healing, usable, equipment, cards, MVP rewards, treasure boxes) and the death penalty,
  from 0.5x to 100x or any whole multiplier, plus the Taekwon Mission's kills and fame. Saved and applied at once,
  with no restart. Its Gameplay page switches: job changes (quests or instant), party content (normal or solo),
  MVP difficulty, whether a 90%-overweight character may attack, Taekwon Ranker perks after rebirth (full, partial or
  off), the Taekwon level cap (175 or the official 99), and the Christmas event.
- **Server Rules page**: the same rules on one glass sheet beside Settings, in six tabs (Difficulty, Classes,
  Economy, World, Events, Quality of life); the GM changes them there by tap, everyone else sees them read-only.
- **MVP difficulty**: *Original*, *Story* or *Heroic*. Story and Heroic scale every MVP so it can be soloed: no
  one-shots from full HP, a long fight rather than a quick one, its real skills and summons kept. In Story, if you
  fall you get back up next to it and it keeps its damage; Heroic gives you one life.
- **Private MVP room** in Prontera, free.
- **Solo party content**: Endless Tower, Sealed Shrine, Orc's Memory, Nidhogg's Nest and other "party of 2+"
  instances and quests let a party of one in.
- **Free mercenaries** with a 14-day contract, **Reset Master** (free stat and skill resets at any level), a free
  **Card Remover** that never breaks the card or the item, an **Appraiser** that identifies the whole bag, and an
  optional **Job Master** for instant job changes (off by default, so the job quests stay).
- **Items come identified** (a server rule), and one player's account storage and cart take items a multiplayer
  server would keep out.
- **Kafra Porter and bank**: earn a Kafra Storage Bell for storage anywhere and a porter who sells your junk; the
  bank without the trip to Rock Ridge.
- **Bulk Buyer Clerk** in Prontera sells buying-store licenses, so a merchant can open a buying store without hunting
  for rAthena's two stock NPCs.
- **Wing Smith**: forges ten wings (costume garments with small bonuses) from monster drops and zeny.
- **Auto-loot** you can filter: everything, cards and gear only, or your own list.
- **The Keeper of Ages**: switch towns to earlier eras: Classic Payon, Classic Izlude, Classic Alberta, Ruined Morroc
  and the snowy Christmas towns. The server side is included; the old maps come from your own data
  (data/README.md "Era maps").
- **The Satan Morroc story, solo**: the Episode 12 storyline and the rebuilding of Morroc, ending in the Satan Morroc
  fight, tuned as a battle of attrition you can win alone.

### GM tools

The single-player account (`player`) is a GM (level 99), so on your own servers you have:

- rAthena's `@` commands in the chat line (`@item`, `@warp`, `@lvup`, `@mobinfo` and the rest).
- The warper's **More** menu: Server Settings, the Keeper of Ages, and "Unlock every place".
- The Server Rules page's edit controls (above).

## Combat feel

- **Hit-stop and a flash** on criticals and big skill hits, optional screen shake on big hits and MVP kills.
- **Phone haptics and controller rumble**, each with its own strength.
- **Boss warnings**: when an MVP starts a dangerous cast, a banner names the skill, a cast bar counts down, and the
  area it will hit is marked on the ground.
- **Target frame** with the monster's real HP, level, element, race and size, and how well your current attack works
  on it ("Fire ▲ 150%").
- **Combo and kick windows** (Taekwon kicks, Monk combos) light up on the hotbar; cooldowns and every status icon
  are shown.
- **Chill auto-attack** (optional): when a target dies, you move on to the next of the same monster nearby.
- **Auto potion** and **use best potion**: drinks the smallest potion that covers what you've lost (not in town).

## Gear and items

- **Gear compare**: any item side by side with what you're wearing, with ▲/▼ differences, "can't equip" reasons and
  your exact new totals (ATK, MATK, DEF...), worked out by the in-app server without equipping anything. In the bag,
  shops, storage and the pickup feed.
- **Stat and skill preview**: see what +1 STR or the next skill level would do before you spend the point.
- **Gear sets**: up to five named loadouts, swapped with one press.
- **Filters, sort orders, favourites, junk marking and "New" marks** in the bag and storage; upgrade arrows on gear
  that beats what you wear.
- **Loot you can't miss**: drops glow by rarity, cards and rare gear get a light beam, and a pickup feed lists what
  you picked up.

## Goals and collections

- **The Journal**: achievements, a bestiary, a card album and lifetime stats.
- **Achievements**: kills, levels, job changes, every MVP, exploring, wealth, refining, cards, play time and more.
- **Bestiary**: every monster, a silhouette until you meet it; then its sprite, stats, element, drops and where it
  spawns, sortable A to Z.
- **Card album** with card sets, and **stats** (time played, monsters defeated, MVPs, deaths, zeny, maps, cells
  walked) kept in your save.

## Looks and performance

- **Optional "Looks"** (Off / Low / High): flickering torch light, soft shadows, bloom and colour grading, smoother
  sprite edges. Off keeps the classic look.
- **Frame rate**: 60 steady (the default), 30 for battery, and on a screen faster than 60 Hz a third choice: 120 on a
  ProMotion iPhone, **Max** on computers and the Deck (the screen's full rate: 90, 120, 144 Hz...).
- **Smoother map changes**: loading work moved off the frame.

## Comfort and accessibility

- **Text size**: Small, Normal, Large or Huge; every window grows to fit.
- **Colour-blind palettes** for HP/SP, enemies, item rarity and the like, plus an optional full-screen colour
  filter.
- **Remap every controller button**, swap A/B, hold or toggle for the hotbar sets.
- **Big touch targets** everywhere.

## Under the hood

- The client is nostalRE, a Rust/wgpu Ragnarok client (client/), and the server is rAthena (server/); each platform's
  host (ios/, mac/, windows/, linux/, android/, deck/) runs the three servers in-process, each as its own library
  with its own copy of rAthena's globals, saving to a local SQLite database.
- It speaks the real 2025-07-16 game protocol; the extras (gear compare, matchup, stat preview, server rules) are
  custom requests a normal server simply ignores, and the client falls back to plain behaviour on a stock server.
- Every way the server differs from stock rAthena is listed in docs/SERVER-MODS.md.

## Not there yet

- **Trading** and **browsing another player's vending shop** are built but untested, since a solo world has no one to
  trade with.
- Windows, Android and Linux are newer than the iPhone, Mac and Deck builds and have had less play.
