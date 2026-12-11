# PlayRO server mods: the manifest (sm, d57h)

Every way PlayRO's server differs from stock rAthena, and every client feature that relies on one. Use it to tell
what another rAthena server would need to run with this client.

**Baseline.** server/ is stock rAthena `d4b8e7b8f` (6 Oct 2026, "Remove duplicate Trade block from Sinulog Hat
(#10109)") plus si-klyde's nostalRE / Ragnarok Solo changes (github.com/si-klyde/rathena-nostalre) plus PlayRO's.

PlayRO's own data sits outside server/, in `ios/server-data`. The build scripts append or copy it into the bundle
(`ios/scripts/package.sh`, `mac/build.sh`, `windows/build.sh`, `linux/build.sh`, `android/build.sh`,
`deck/build-deck.sh`). `NOSTALRE_UPSTREAM_SERVER_DATA=1` leaves all of it out, which gives a near-vanilla data set; the
C++ stays PlayRO's. The in-process glue lives in `ios/servers/*.cpp`.

**Columns.**

- Type: C++, conf, db, script, host.
- Switch: the battle config key or script variable, with its default.
- Runtime: whether it can be changed without a restart.
- Client: the client features that depend on it (ids from the client table further down, C1..C23).

"none" in Switch means the mod is always on.

## Counts

| Category | Mods | With a switch | Of them C++ |
|---|---|---|---|
| Difficulty | 6 | 4 | 6 |
| Classes | 8 | 5 | 6 |
| Economy | 8 | 3 | 0 |
| World | 12 | 7 (the five eras + the Kafra follows them; mw's `restored_warps`) | 1 |
| Events | 3 | 1 | 0 |
| Quality of life | 19 | 10 (map fog, client side; jx's `journal_items`, `drop_lookup`; qs's `solo_item_storage`, `solo_item_drop`; id's `auto_identify`; pk's `portable_storage`, `porter` (and `porter_trip`); kb's `kafra_bank`; qh's `quest_objects_hidden`; 2 more conf-only) | 5 |
| Infrastructure | 18 | 2 | 8 |
| **Total** | **74** | **32** | **26** |

Client features that depend on a server mod: 31 (C1-C31). Since sr (d57h, phase 2 steps 1-5) the client asks: the
capability handshake (`server-rules` below) tells it which mods the server has, and C1-C4, C6 (warper hops), C8 (PlayRO
pins), C11, C16 and C21 gate on it. See "Gated since sr" under the client table.

## Difficulty

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `mvp-difficulty` | Story/Heroic numbers for every MVP and its summons as they appear: blow and skill damage %, a per-hit cap as a % of the player's max HP, heal per mille, damage taken from lasting HP, a minimum hit rate. Story: a fall rises near the MVP, with no death penalty. Heroic: a fall starts the fight over. Also the MVP kill log. | C++ + script | mob.cpp `mob_prs_mvp_apply`, `mob_prs_mvp_refresh`; pc.cpp `pc_dead` (`@prs_mvp_fight`); battle.cpp (`prs_hit_min`); script `prsmvprefresh`. Commits `05444bd75`, `0dac985d5`, `580146096`; `374d7d0d7` (xr: rise grace `$@PRSMvp_grace`, a fall and the MVP's death within 5 s in either order, `prs_mvp_won_*`/`prs_mvp_fell_*`, OnRisen). `npc/custom/playro/mvp_difficulty.txt` (`$@PRSMvp_*` numbers, OnRise, `$PRS_mvp_test` GM debug bits, `$PRS_mvp_queue$`) | `$PRS_mvp_difficulty` 0 Original / 1 Story / 2 Heroic (0); sr: rule `mvp_grace` (ms, 5000; `$@PRSMvp_grace`), kept in `$PRS_mvp_grace` (0 as -1) | yes (`prsmvprefresh` updates live MVPs) | none (the client's boss warning is local) |
| `mvp-restrip` | At a Story MVP rise, gear a strip skill took off goes back on | C++ | pc.cpp `pc_prs_strip_restore`, status.cpp; script `prsrestrip`. Commit `940e9fb5c` | follows `$PRS_mvp_difficulty` == 1 | yes | none |
| `mob-numbers` | Per-monster damage numbers for scripts: `setunitdata` `UMOB_PRS_ATKRATE`, `UMOB_PRS_SKILLRATE`, `UMOB_PRS_HITCAP`, `UMOB_PRS_HEALRATE`, `UMOB_PRS_SLAVERATE`, `UMOB_PRS_SLAVEHP`, `UMOB_PRS_LOG`; `prs_log` ShowInfo logs; heal rate per mille | C++ | battle.cpp, mob.hpp/.cpp, script.cpp/.hpp, script_constants.hpp, status.cpp. Commits `713fbc2d8`, `2665b7a93` | none (an API; 0 = official) | n/a | none |
| `maxhp-wrap-fix` | `status_set_maxhp` lowering below current HP no longer wraps (an unsigned wrap had healed the monster) | C++ | status.cpp, commit `713fbc2d8` | none (bug fix) | n/a | none |
| `overweight-attack` | At 90%+ weight a normal attack is refused too (kRO's rule). Covers the attack request, `unit_can_attack` and walk-then-attack. The client is told with ZC_ACK_TOUSESKILL skill 0, cause 9 | C++ + conf | clif.cpp `clif_parse_ActionRequest_sub`, pc.cpp `pc_overweight_*`, unit.cpp, battle.cpp; `conf/battle/player.conf`. Commit `8ece033c9` | battle `overweight_blocks_attack` (yes); rule `overweight_attack`, kept in `$PRS_overweight_attack` (sr: the flag's value, 0 as -1; the old inverted `$PRS_ow_attacks`, 1 = attacks land, is read once and removed) | yes | C13 |
| `solo-party` | `instance_check_party` counts a party of one; a party of one is made at login | C++ + script | script.cpp (commit `f14f0b1bc`); `npc/custom/playro/solo_party.txt` | `$PRS_solo_party` (0) | yes | C14 |

## Classes

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `tk-mission-kills` | Taekwon Mission kills per mission. The kill count rides in the mission id's upper 16 bits. Quiet progress (result 120) after each kill and at login (`tk-mission-quiet-pkt`) | C++ | battle.cpp/.hpp, clif.cpp/.hpp (`clif_mission_quiet`; `RA_EMBEDDED` only until sr lifted the guard: every build now), mob.cpp. Commit `eb689bee8` | battle `taekwon_mission_kills` (100, range 1-250); Server Settings `$PRS_tk_kills`; fame per mission is stock `fame_taekwon_mission` (`$PRS_tk_fame`) | yes | C11 |
| `tk-mission-quiet` | Taekwon Mission with a mission already set answers with its info only (no "Skill has failed" each use) | C++ | skills/taekwon/mission.cpp. Commit `7b943ee9c` | none | n/a | C11 |
| `rk-after` | A top-10 Taekwon who becomes SG/SL/SE/SR (Baby too) keeps the Ranker perks: Full 3x HP/SP, every TK skill, kick chains; Partial 2x. The rank is kept in char var `PRS_TKRANK`; `clif_ranklist` shows him at that place in the Taekwon list; `prstkrefresh` re-applies | C++ + conf | pc.cpp/.hpp (`pc_taekwon_rank_after`, `pc_taekwon_ranker_perks`, `pc_taekwon_kick_chains`, `pc_taekwon_refresh`), clif.cpp, skill.cpp, status.cpp, script.cpp `prstkrefresh`; `conf/battle/player.conf`. Commit `17920df49` | battle `taekwon_ranker_after` 2 Full / 1 Partial / 0 Off (2); rule `rk_after`, kept in `$PRS_ranker_after` (sr: the flag's value, 0 as -1; the old inverted `$PRS_rk_after`, 0 Full / 1 Partial / 2 Off, is read once and removed) | yes (`prstkrefresh`) | C12 |
| `rk-cap` | Taekwon / Baby Taekwon base level cap 175. EXP banked at 99 counts at login. With the cap past 99 their stats go to 130 (Baby Taekwon 117: `max_third_parameter` / `max_baby_third_parameter`, `pc_maxparameter`); set back to 99, stats above it are cut to 99 and the points given back (`pc_taekwon_clamp_stats`, login and `prstkrefresh`) | C++ + db + conf | pc.cpp, clif.cpp (login block); `db/re/job_exp.yml`, `db/re/job_basepoints.yml` edited **in place** (not db/import). Commits `17920df49`, `be7736608` (stats) | battle `taekwon_max_base_level` (175, official 99); `$PRS_rk_cap` (1 = 99) | yes | C12 (175 in `job_tables.rs`) |
| `jobs-instant` | Job Master in Prontera (stock jobmaster.txt copy, no platinum skills), hidden unless switched on | script | `npc/custom/playro/job_master.txt` | `$PRS_jobs_instant` (0, quests) | yes | atlas pin (C8) |
| `reset-master` | Free stat and skill reset at any level, in Izlude | script | `npc/custom/playro/reset_master.txt` | rule `reset_master` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_reset_master` (-1 off) | yes | atlas pin (C8) |
| `hair-styles` | Hair style caps per sex and race (`pc_max_hair_style`): female 83, male 64, Doram 10 | C++ + conf | pc.cpp/.hpp, atcommand.cpp, script.cpp, status.cpp, battle.cpp/.hpp; `conf/battle/client.conf` `max_hair_style`. Commit `f7be1ba14` | battle `max_hair_style_male` (23 in code, 64 in conf), `max_hair_style_doram` (10) | conf only | character creation / stylist art |
| `gank-boss` | No Gank failure line from a monster that cannot be stolen from (boss, already stolen from) | C++ | skill.cpp. Commit `f7be1ba14` | none | n/a | none |

## Economy

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `rates` | Base/job/quest EXP and drop rates by kind (common, heal, use, equip, card for normal/boss/MVP; MVP rewards; treasure). Presets 0.5x-100x or a custom multiplier, GM only | script (stock battle flags) | `npc/custom/playro/server_settings.txt` (`F_PRS_*`, `$@PRS_key$`) | `$PRS_base`, `$PRS_job`, `$PRS_quest`, `$PRS_common`, `$PRS_heal`, `$PRS_use`, `$PRS_equip`, `$PRS_card`, `$PRS_mvp`, `$PRS_treasure` (unset = the conf's value; 0 stored as -1) | yes (monster data reloaded) | none |
| `death-penalty` | Base/job EXP lost on death | script (stock flags) | `server_settings.txt` | `$PRS_death_b`, `$PRS_death_j` (conf) | yes | none |
| `autoloot` | Drops fall to the ground again; the player's Auto-loot setting turns on rAthena's autoloot for him through the embedded map server | conf + host | `ios/server-data/battle_conf.append.txt` (`item_auto_get: no`, overriding nostalRE's `item_auto_get: yes` in `conf/battle/drops.conf`, commit `cfe035ab9`); `ios/servers/map_compare.cpp` `nostalre_map_set_autoloot`, `nostalre_map_set_autoloot_filter` | client setting `auto_loot`; sr: rule `item_auto_get` (off; rAthena's flag, every player), kept in `$PRS_item_auto_get` | yes (per player) | C16 |
| `appraiser` | Identifies the whole bag for 40 z an item, Prontera only | script | `npc/custom/playro/appraiser.txt` (+ Christmas Prontera copy in `era_towns_npcs.txt`) | rule `appraiser` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_appraiser` (-1 off) | yes | C8 |
| `card-remover` | Wise Old Woman: free card removal that never fails | script | `npc/custom/playro/card_remover.txt` | rule `card_remover` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_card_remover` (-1 off) | yes | C8 |
| `buying-clerk` | Bulk Buyer Clerk sells buying-store licences in Prontera (stock terms) | script | `npc/custom/playro/buying_store.txt` | rule `buying_clerk` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_buying_clerk` (-1 off) | yes | C8, C22 |
| `wing-smith` | Ten wings forged from drops and zeny; costume garments with bonuses (ws, in progress) | script + db | `npc/custom/playro/wing_smith.txt`; `ios/server-data/db/import/item_db.yml` | rule `wing_smith` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_wing_smith` (-1 off) | yes | C8; garment view 20 aura |
| `mercenary-recruiter` | Free mercenaries, 14-day contracts | script | `npc/custom/playro/mercenary_recruiter.txt` | rule `mercenary_recruiter` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_mercenary_recruiter` (-1 off) | yes | C8, C15 |

## World

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `map-redirect` | Script commands `setmapredirect` and `setmapredirectcell`: every arrival on a map goes to another (field exits, warper, Kafra, save point, @go, login). Anchors, exempt maps, `@playro_cross` | C++ | pc.cpp/.hpp (`pc_setpos`), script.cpp. Commits `2cf84af10`, `4c23516c5` | none (an API) | n/a | none |
| `era-registry` | Keeper of Ages in Prontera: era switches and their town routes (`F_ERA_Add`, `F_ERA_Route`, `F_ERA_Apply`, `$@ERA_*`); GM only | script | `npc/custom/playro/era_keeper.txt` | the `$PRS_era_` keys below | yes | C8 |
| `era-payon` | Classic Payon (payo2, pa2_in01) | script + conf + db + client data | `npc/custom/playro/old_payon.txt`; `map_conf.append.txt`; `db/import/map_index.append.txt`, `db/import/map_cache.dat`; client `ios/assets/extra-data` | `$PRS_era_payon` (0) | yes | atlas A lines (C8), routes (C6) |
| `era-morocc` | Ruined Morroc (morocc_fut) | script + conf + db | `npc/custom/playro/ruined_morocc.txt`; same conf/db | `$PRS_era_morocc` (0) | yes | as above |
| `era-izlude` | Classic Izlude (izlude_old) | script + conf + db | `npc/custom/playro/era_towns.txt`, `era_towns_npcs.txt` (generated by `ios/scripts/playro-era-npcs.py`) | `$PRS_era_izlude` (0) | yes | as above |
| `era-alberta` | Classic Alberta (alberta_old) | as era-izlude | as era-izlude | `$PRS_era_alberta` (0) | yes | as above |
| `era-xmas` | Christmas towns (prt_xmas, prt_chxmas, gef_xmas, alb_xmas, alde_xmas) | as era-izlude | as era-izlude | `$PRS_era_xmas` (0) | yes | as above |
| `era-kafra` | An era town's Kafra offers its base town's teleport list | script (stock file edited) | `npc/kafras/functions_kafras.txt`, commit `e1ea8221a` | follows the eras | n/a | none |
| `closed-fields` | 57 field warps that Renewal closed between 35 maps, reopened, plus the pre-renewal monsters of 12 fields; the Sograt fields `moc_fild04-06/08-10/14/15` loaded again (sd, wx) | script + conf | `npc/custom/playro/closed_fields.txt` (generated by `ios/scripts/playro-closed-fields.py`); `map_conf.append.txt` | rule `closed_fields` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled (its warps; the monsters stay)), kept in `$PRS_closed_fields` (-1 off) | yes | C6, C7 |
| `payon-fields` | Payon Forest 5 and 11 links and monsters | script | `npc/custom/playro/payon_fields.txt` | rule `payon_fields` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_payon_fields` (-1 off) | yes | C6, C7 |
| `restored-warps` | Warps kRO's minimaps paint that rAthena leaves out, between maps it loads (mw, d57; playtest: "Geffen dungeon B3 has a red dot to go down, but I can't get to B4"): Geffen Dungeon B3 -> B4 (`gef_dun02` 215,67 -> `gef_dun03`, npc/warps/dungeons/gef_dun.txt's commented `gefd03`), Umbala Dungeon 2 -> Yggdrasil Tree (`um_dun02` 125,163 -> `yggdrasil01`, Renewal's commented `nwarp1`; one way, as pre-renewal). Found by `ios/scripts/minimap-warps.py` (every map's painted dots against the loaded warps) | script | `npc/custom/playro/restored_warps.txt` | rule `restored_warps` (on; `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_restored_warps` (-1 off) | yes | C6, C7, C31 |
| `nostalre-world` | nostalRE's world fixes. Monsters for `prt_fild08a-d` (`academy_fields.txt`); Izlude NPCs duplicated into the novice copies `izlude_a-d` (`izlude_copies_npcs.txt`); 40 stock npc files edited in place (Renewal Izlude on every build, no airship docks, NPC/warp cells for the current map data) | script + stock npc edits | `ios/server-data/npc/custom/nostalre-ios/academy_fields.txt`, `izlude_copies_npcs.txt`; upstream `npc/**` in commit `f7be1ba14` | none | n/a | C9 (quest pins), C6 |

## Events

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `xmas-event` | rAthena's Christmas event at runtime: Santa Porings, Antonio, Christmas Goblins/Jakks/Orcs, Father Christmas in Lutie (xr, in progress) | script | `npc/custom/playro/christmas.txt`; Server Settings row | `$PRS_xmas_event` (0) | yes | none |
| `satan-morroc-story` | Episode 12 Satan Morroc story in Ruined Morroc, solo. A world state, a rebuilding effort and per-monster fight numbers (`$@PRSMoc_*`) | script + db | `npc/custom/playro/satan_morroc_story.txt`; `db/import/quest_db.yml` | world state `$PRS_moc_story` (0 ruins / 1 / 2 rebuilt), `$PRS_moc_rebuild`; char vars `PRS_moc_brick`, `PRS_moc_wood`, `PRS_moc_purge`, `PRS_moc_final`; reachable only with `$PRS_era_morocc` | n/a | quest log, C9 |
| `item-quests` | Stock item quests (bring N items, get a headgear) set a quest-log entry (ids 89000+). Our copies of 15 stock quest files replace theirs with `delnpc` | script + db | `npc/custom/playro/item_quests.conf`, `item_quests.txt` (`F_PRQ_Want`), `item_quests/*.txt` (generated by `ios/scripts/item-quests.py`); `db/import/quest_db.yml` | none | n/a | C10 |

## Quality of life

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `journal` | A whisper to `NPC:PRS_Journal` (sr: its OnWhisperGlobal; the NPC's exname) or the `@journal` command (bindatcmd, group 0; kept for older clients). Counters, bestiary, maps visited, cards, stats, save point. Replies as `PRJ|` lines (dispbottom) | script | `npc/custom/playro/journal.txt`; char vars `PRJ_km`, `PRJ_kn`, `PRJ_mvp`, `PRJ_maps$`, `PRJ_known$`, `PRJ_fw`, `PRJ_cards`, `PRJ_kills`, `PRJ_deaths`, `PRJ_mvps`, `PRJ_min`, `PRJ_walk`, `PRJ_zeny`, `PRJ_zlast`, `PRJ_sets`, `PRJ_since` | none | n/a | C1, C2, C3 |
| `achievements` | PlayRO's achievements 900000+, completed by journal.txt | db + script | `ios/server-data/db/import/achievement_db.yml` (generated by `ios/scripts/playro-achievements.py`) | none | n/a | C4 |
| `warper` | Unlock warper, 49 NPCs: free warps to places been to (`PRW_<map>` per character; `#PRW_<map>` account-wide with `$@PW_AccountWide = 1`, off; `PRW_recent$`, `PRW_fav$`, `PRW_last$`). A place unlocks on entering it (map event), on entering an era copy the world map draws at it (`izlude_a`-`d`, `payo2`, `prt_fild08a`-`d`, `moc_fild20`-`22b`...; `eclage` for Eclage's row), and (wm, d57l) whenever the Journal has it: `F_PRW_FromJournal` at login and at each warper talk, journal.txt's map command (so "New area discovered" is on the warper; d57: no longer the fog seed's guessed places). d59z: `F_PRW_Repair` (once, `PRW_fix`, at login and warper talk) locks again the fog-seed places d57l-d57m unlocked but the character never entered (in `PRJ_known$`, not `PRJ_maps$`; save point, map and job towns kept; a character with every place open keeps them). Destinations: the stock warper's plus wm's EXTRA (Morroc Ruins, Freya's Grand Temple, Archer Village, Byalan Island, Sunken Ship Island); `ios/scripts/warper-discovery-check.py` checks the client's discoveries against them. Menu markup `#tab#`/`#tab*#`/`#back#`/`#sel#`; GM "More" tab (Server Settings). fx3 (rv3 W7): no Next page before the list (its two lines stay over it), the "Past eras" tab (was "Era") only while an era is on; favourite stars for a client that asks (`caps#page#star` -> `@PRS_star`): place rows "#fav#"/"#fav*#" each followed by a "#star#" row whose answer toggles the favourite ("Edit favourites" kept for other clients and the controller) | script | `npc/custom/playro/warper.txt`, `warp_destinations.txt` (generated by `ios/scripts/playro-warp-data.py`), `journal.txt` (`S_Map`, `seed`) | rule `warper` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_warper` (-1 off) | yes | C5, C6, C8, C3 (fog seed) |
| `healer` | Free heal and buffs, one beside each warper (41) | script | `npc/custom/playro/healer.txt` | rule `healer` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_healer` (-1 off) | yes | C8 |
| `getting-started` | fx3 (rv3 F7): a Novice off the ship in Izlude (21008 done) gets PlayRO's quest 88001 "Getting started" ("Visit the Criatura Academy"; the card routes to the academy's door, izlude 127,255); walking into iz_ac01 completes it with a line on the trainers. `loadevent` on izlude and iz_ac01 | script + db | `npc/custom/playro/getting_started.txt`, `db/import/quest_db.yml` (88001) | rule `getting_started` (on; `F_PRS_Switch`, the script also checks `F_PRS_SwitchGet`), kept in `$PRS_getting_started` (-1 off) | yes | quest_targets.txt `Q@getting-started` |
| `mvp-room` | Private MVP room (stock mvp_room.txt), free | script | `npc/custom/playro/mvp_room.txt` (reads `$PRS_mvp_difficulty`) | rule `mvp_room` (on; sr: `F_PRS_Switch`, every NPC of its file enabled or disabled), kept in `$PRS_mvp_room` (-1 off) | yes | C8 |
| `mvp-exp-message` | MVP EXP reward said as a chat line | conf | `conf/battle/client.conf` `mvp_exp_reward_message: yes` (`f7be1ba14`) | conf | no | chat |
| `homun-growth-off` | No homunculus level-up stat report | conf | `conf/battle/homunc.conf` `homunculus_show_growth: no` (`f7be1ba14`) | conf | no | none |
| `hp-bar-all` | Monster HP bar (0x0977) for every packet version | C++ | `src/custom/defines_post.hpp` `SOLO_MONSTER_HP_BAR`, mob.cpp, clif_packetdb.hpp (`f7be1ba14`) | compile-time | no | C20 (stock from 20120404 anyway) |
| `elemental-atk-fix` | An elemental's ATK is never negative | C++ | elemental.cpp (`f7be1ba14`) | none | n/a | none |
| `map-fog` | World-map fog from the Journal's visited and known maps | client + script | client `world_atlas/fog.rs`; journal.txt | client `comfort.map_fog` | yes | C3 |
| `journal-items` | The Journal's Items page (jx, d57h): every item the character has ever owned, kept by journal.txt. The client reports what the bag, the cart and the storage hold (`item <id,..>`, answered `PRJ|i|`); a character's first sync seeds the list once from the bag (`getinventorylist`) and, by `query_sql`, the cart (`cart_inventory`) and the account's storage (`storage`) | script | `npc/custom/playro/journal.txt` (`item` verb, `S_ItemSeed`); char vars `PRJ_items`, `PRJ_iseed` | rule `journal_items` (on), kept in `$PRS_journal_items` (-1 = off: nothing kept or sent) | yes | C24 |
| `drop-lookup` | "Where does it drop?" (jx, d57h): journal.txt answers `drops <mob,..>` with this server's own rates (`getmobdrops`: after `item_rate_*` by kind and normal/boss/MVP, `mob_item_ratio`, the logarithmic formula, `item_drop_*_min/max`) as `PRJ|d|<mob>|<item>:<rate>,..`, and the MVP rewards' adjustment as `PRJ|dm|<item_rate_mvp>,<min>,<max>,<log>`. The Wing Smith's material names are item links (`<ITEM>`) | script | `npc/custom/playro/journal.txt` (`drops` verb); `wing_smith.txt` (links) | rule `drop_lookup` (on), kept in `$PRS_drop_lookup` (-1 = off) | yes | C25 |
| `solo-item-storage` | One player, so no one to keep an item from (qs, d57l): the account's Kafra storage and the cart take items the item db flags `NoStorage` / `NoCart` (the First aid Box chain's potions and crates that every Renewal character opens from level 5 to 95, quest items) and character-bound items, which stay bound (another character of the account may take one out: single player, so allowed). A guild's storage keeps the stock rule | C++ + conf + script | storage.cpp `storage_additem` (only `TABLE_STORAGE`), pc.cpp `pc_cart_additem`; battle.cpp/.hpp; `conf/battle/player.conf`. Commit `54f577adc`. `npc/custom/playro/solo_items.txt` (`F_PRS_SoloItemSet`) | battle `solo_item_storage` (yes); rule `solo_item_storage`, kept in `$PRS_solo_item_storage` (the flag's value, 0 as -1; unset = the conf's) | yes | C26 |
| `solo-item-drop` | The player's own drop (CZ_ITEM_THROW) takes `NoDrop` and bound items: a way to be rid of them (qs, d57l). A status that forbids dropping, a hatched egg and a rental still can't be dropped; a death drop keeps the stock rule. A GM account (group 99, `trade_unconditional`) could always drop them | C++ + conf + script | pc.cpp `pc_dropitem`; battle.cpp/.hpp; `conf/battle/player.conf`. Commit `54f577adc`. `solo_items.txt` | battle `solo_item_drop` (yes); rule `solo_item_drop`, kept in `$PRS_solo_item_drop` (0 as -1) | yes | C26 |
| `auto-identify` | Items come identified (id, d57l; playtest: every unidentified piece meant a walk to the Appraiser, with no point in single player): monster drops, boxes, MVP and quest rewards, `getitem` / `getitem2` with identify 0, `@item2`, a trade or mail, an item on the ground. Unidentified items already in the bag, the cart and the Kafra storage (also the premium storage) are identified as they load at login (map server log `PlayRO id: N unidentified item(s) identified (inventory|cart|storage, name)`); turning the rule on identifies the bag of the character who turned it on at once. Off: rAthena's own behaviour for new items; nothing is un-identified. The Appraiser and Magnifiers stay (the Appraiser has its own switch `appraiser`) | C++ + conf + script | itemdb.cpp `itemdb_isidentified` (the default of mob drops, boxes, quests, getitem), pc.cpp `pc_additem`, map.cpp `map_addflooritem`, intif.cpp `intif_parse_StorageReceived` (the login pass); battle.cpp/.hpp; `conf/battle/player.conf`. Commit `3378ee446`. `npc/custom/playro/auto_identify.txt` (`F_PRS_AutoIdentifySet`) | battle `auto_identify` (yes); rule `auto_identify` "Items come identified", kept in `$PRS_auto_identify` (the flag's value, 0 as -1; unset = the conf's) | yes (new items at once; the cart and storage at the next login) | C27 |
| C28 | The bells (pk): the menu's **Storage** tile (uses the Kafra Storage Bell) and **Porter** tile (its line: "12 junk · about 340 z" or "Away · back in 30 s"), Items' Porter pill (touch). The porter's load is the bag's junk marks less favourites, through the sell guard (no worn, refined, carded or NoSell item, no card, no bell); a question lists it with the zeny, then whispers it. The server's lines become toasts ("Can't open storage · In combat: Orc Skeleton is after you"; "The porter is back · +93 z for 31 items") | `lib/game/porter.rs`, `client/porter.rs`, `client/server_caps.rs` (`PRS|p|`, `PRS|k|`), `lib/ui-component/menu/{mod,glass_menu,home,items}.rs`; `item_db.rs` `no_sell` | portable-storage, porter | `on("portable-storage")` / `on("porter")` and the bell in the bag | No tiles, no pill: the storage at a Kafra; Sell junk at a shop |
| `portable-storage` | The Kafra storage anywhere, earned (pk, d57l; playtest: "we should have to do something to get this"): the **Kafra Storage Bell** (kRO's Ragnarok Zero item 23648, unscripted in stock rAthena) opens the account's Kafra storage when used, and is never used up (item db import `NoConsume`). Refused while a monster within 14 cells has the player as its target (`getareaunits` + `getunitdata` `UMOB_TARGETID`: chasing or fighting you; attacking one makes it target you) and on PvP, WoE and battleground maps; trading, vending, a chat room or an NPC dialog already forbid item use. Earned at the **Kafra Porter Office** (Prontera 169,192) for 10 Jellopy, 5 Fluff, 3,000 z (base 15, Basic Skill 6); once per account (`#PK_STORAGE_BELL`), a lost bell replaced free. A refusal is `PRS|k|x|<why>` | script + db | `npc/custom/playro/kafra_porter.txt` (`F_PK_Storage`, `F_PK_Combat`, the office NPC; `F_PK_RuleGet` / `F_PK_RuleSet`); `db/import/item_db.yml` (23648: Script, `NoConsume`). Stock commands only: loads on any rAthena | rule `portable_storage` "Kafra storage anywhere (Kafra Storage Bell)" (on), kept in `$PRS_portable_storage` (-1 off): off, the office does not offer the bell and the bell refuses | yes | C28 |
| `porter` | A porter sells the bag's junk, Torchlight style (pk, d57l): the **Tool Dealer Bell** (kRO's 23647, same) earned after the Storage Bell (10 Feather of Birds, 10 Clover, 10,000 z, base 20; `#PK_PORTER_BELL`). The client sends its junk list by whispers to `NPC:PRS_Porter` (`load#<n>#<index:amount,..>`, `go#<chunks>`); the server checks each stack again (unworn, unrefined, no card, not favourite, bound or rental, a sell price, not a bell), takes the items at once, and after the trip (rule `porter_trip`, 45 s) pays the NPC sell price with the player's own Overcharge (as a shop's sale). One trip at a time; a trip under way outlives a logout (`PK_AT`, `PK_ZENY`, `PK_N`; paid at login). A pet out shows a money emote as it leaves and comes back. The bell rung from the bag asks the client to send (`PRS|p|u`). State `PRS|p|s|..`, back `PRS|p|b|<zeny>|<items>`, refusal `PRS|p|x|<why>` | script + db | `kafra_porter.txt` (`PlayRO_Porter::PRS_Porter`, `F_PK_Send`, `F_PK_Pay`, `F_PK_State`, `F_PK_PorterBell`); `db/import/item_db.yml` (23647); char vars `PK_AT`, `PK_ZENY`, `PK_N` | rule `porter` "Porter sells your junk (Tool Dealer Bell)" (on), kept in `$PRS_porter` (-1 off); rule `porter_trip` "Porter's trip (seconds)" (45, 10-600), kept in `$PRS_porter_trip` (unset = 45) | yes | C28 |
| `kafra-bank` | The bank without the trip to Rock Ridge (kb, d57n; playtest): rAthena's bank (stock `feature.banking`, the account's `#BANKVAULT`) is opened by `openbank`, which stock data uses only at Rock Ridge's GC Bank clerk. Every Kafra's menu offers **Use the Bank** before Cancel (not the guild castles' Kafras); the **Kafra Storage Bell** opens it too through the client's menu tile **Bank** (a whisper `open` to `NPC:PRS_Bank`; the bell in the bag, not on a PvP / WoE / `nobank` map, no monster after you: pk's `F_PK_Combat`). A refusal is `PRS|k|b|<why>`. The bank window itself is the client's (bw: ZC_UI_OPEN 0, 0x09a6-0x09ab) and needs no mod | script | `npc/custom/playro/kafra_bank.txt` (`PlayRO_Bank::PRS_Bank`, `F_KB_Bell`, `F_KB_RuleGet` / `F_KB_RuleSet`; sets `$@PRS_kafra_bank_loaded`); `npc/kafras/functions_kafras.txt` (`94c65a162`: the entry, shown only while that file is loaded and the rule is on). Stock commands only | rule `kafra_bank` "Bank at every Kafra (and the Storage Bell)" (on), kept in `$PRS_kafra_bank` (-1 off): off, the Kafras leave the entry out and the bell's Bank refuses | yes | C29 |
| `quest-objects-hidden` | Quest objects hidden from a player off their quest (qh, d57o; playtest: the heaps, traces and marks in the fields that do nothing when you are not on their quest, e.g. ein_fild09's Suspicious Heap of Earth, should stay hidden until you are). The table `quest_objects_data.txt` is generated by `ios/scripts/quest-objects.py` from the loaded npc scripts: a prop or invisible spot (never a person, a shop, a warp, a Kafra, an achievement treasure chest, a walk-in trigger, an NPC its own script hides at start) whose click first checks the quest log or a character variable and, when that fails, ends at once or only says a line; the condition is the NPC's own, copied verbatim (235 objects on 42 maps at d57o, 103 of them held by a variable something on their own map may set: those only with `quest-var-watch`; hand decisions in `ios/scripts/quest-objects-hand.tsv`). `quest_objects.txt` cloaks each for the player while that condition holds (per-character `cloakonnpc <name>,<char id>`), at a map load (`OnPCLoadMapEvent`, `loadevent` set on the table's maps only) at a quest change (`OnPCQuestUpdateEvent`, mod `quest-update-event`; on stock C++ the next map load catches up) and at a change of a watched quest variable (`OnPCQuestVarEvent`, mod `quest-var-watch`; `quest_objects_watch.txt` names the 22 variables with `prswatchreg`); it only shows what it hid, so a quest's own hiding stays. A whisper `what#<gid>` to `NPC:PRS_QuestObj` answers `PRS|q|<gid>|<quest ids>` (the client's note names the quest) | script (+ C++ event) | `npc/custom/playro/quest_objects.txt` (`PlayRO_QuestObjects::PRS_QuestObj`, `F_QH_Check`, `F_QH_RuleGet` / `F_QH_RuleSet`), `npc/custom/playro/quest_objects_data.txt` (`F_QH_Map`, `F_QH_Maps`, `F_QH_Off`, `F_QH_Watch`, `F_QH_Quests`, `F_QH_Self`; generated), `npc/custom/playro/quest_objects_watch.txt` (`PlayRO_QuestObjWatch`, generated; needs PlayRO C++: `prswatchreg`). quest_objects.txt and the table: stock commands only | rule `quest_objects_hidden` "Hide quest objects until you are on the quest" (on), kept in `$PRS_quest_objects_hidden` (-1 off): off, nothing is hidden (at once for the player who turned it off, at the next map load for others) | yes | C30 |

## Infrastructure

| Id | What | Type | Files and commits | Switch (default) | Runtime | Client |
|---|---|---|---|---|---|---|
| `embedded-hooks` | Servers as threads of the host app: core loop hook, per-server log, no signal ownership | C++ | core.cpp/.hpp, showmsg.cpp/.hpp, `RA_EMBEDDED`. Commit `aac1db24b` | compile-time `RA_EMBEDDED` | no | all host hooks |
| `embedded-ffi` | Map-server functions for the host: `nostalre_map_compare`, `nostalre_map_matchup`, `nostalre_map_stat_preview`, `nostalre_map_set_autoloot`, `nostalre_map_save_all`, `nostalre_map_walk` | C++ (outside the repo) | `ios/servers/map_compare.cpp`, `map_save.cpp`, `map_walk.cpp`, `entry.cpp`, `entry_main.c` | host hook registered | n/a | C16, C17, C18, save |
| `sqlite` | Embedded SQLite backend, schema converter, compat test; query fixes for SQLite precedence (char.cpp) and trailing-space login IDs (loginclif.cpp) | C++ + tools | `src/common/sql_sqlite.cpp`, `sql.hpp`, `3rdparty/sqlite`, `tools/mysql2sqlite.py`, `src/tool/sql_compat_test.cpp`, CMake. Commit `f7be1ba14` | compile-time `ENABLE_SQLITE` | no | none |
| `build-paths` | `RA_KEEP_CWD`, overridable CMake output dirs | C++ | core.cpp, CMakeLists (`f7be1ba14`) | env | no | none |
| `packet-obfuscation-off` | Packet obfuscation off | C++ | `src/custom/defines_post.hpp` (`f7be1ba14`) | compile-time | no | network layer |
| `local-only-conf` | Login, char and map servers bound to 127.0.0.1; pincode off; instant character delete | conf | `conf/login_athena.conf`, `conf/char_athena.conf` (`login_ip`, `bind_ip`, `char_ip`, `char_del_delay: 0`, `pincode_enabled: no`), `conf/map_athena.conf` (`map_ip`), `conf/web_athena.conf` (`f7be1ba14`) | conf | no | C18 (`127.*` = loopback walk) |
| `welcome-text` | A new player's chat at login: PlayRO's welcome line instead of rAthena's MOTD ("Welcome to rAthena! ... report any bugs"), and no version line ("Cannot determine SVN/Git version."). Presentation only (fe) | conf | `ios/server-data/battle_conf.append.txt` (`display_version: no`), `ios/server-data/map_conf.append.txt` (`motd_txt`), `ios/server-data/npc/custom/nostalre-ios/motd.txt` | conf | no | none |
| `ip-rules-off` | No flood guard on the app's own localhost links | conf | `ios/server-data/packet_conf.append.txt` (`enable_ip_rules: no`) | conf | no | none |
| `autosave` | Characters saved every 60 s on Mac and Deck. iOS keeps the stock 300 s and saves on background instead | conf (build scripts) | `mac/build.sh:96`, `deck/build-deck.sh:86` (`autosave_time: 60`); `conf/map_athena.conf` | conf | no | none |
| `conf-staging` | Bundle staging: the append files, `db/import` copies, `map_index`, `map_cache`; Mac `NOSTALRE_PORT_OFFSET` | host / build | `ios/scripts/package.sh`, `mac/build.sh`, `deck/build-deck.sh`; `ios/server-data/map_conf.append.txt`, `scripts_custom.append.txt`, `battle_conf.append.txt`, `packet_conf.append.txt`; `ios/host/src/main.rs`, `mac/host/src/main.rs` | `NOSTALRE_UPSTREAM_SERVER_DATA` | no | — |
| `gm-account` | The host seeds account `player` in group 99 (GM). Server Settings, the Keeper of Ages, the warper's "More" tab and every @command depend on it | host | `ios/host/src/account.rs` | env `NOSTALRE_GM=0` | no | C21 |
| `first-char` | First character created and entered on first launch | host | `ios/host/src/chars.rs`, `main.rs` | env | no | login flow |
| `lifecycle` | Save-all on background/focus loss/sleep; ordered shutdown; quick resume (`resume_char`) | host | `ios/host/src/lifecycle.rs`, `mac/host/src/lifecycle.rs`, `deck/host/src/lifecycle.rs`; `ios/servers/map_save.cpp` | none | n/a | resume |
| `windows-build` | rAthena for Windows (win): built with MinGW-w64 as in-process DLLs; the embedded server's log goes through the FILE* path on Windows too (showmsg's console path only for a standalone Windows server), and `IsCurrentUserLocalAdministrator`'s MSVC `__try/__finally` only under `_MSC_VER`. No gameplay change; preprocessor-only elsewhere | host / build (C++ portability, compile-time) | showmsg.cpp, winapi.cpp; `windows/servers/build-servers.sh`, `windows/build.sh` (Windows' conf/import lines: the Mac's ports, `bind_ip`/`char_ip`/`map_ip` 127.0.0.1, `autosave_time: 60`). Commit `7a1588630` | none (build) | n/a | none |
| `cloud-save` | Optional cloud save of `ragnarok.db`: meta compare at launch, lock heartbeat, periodic upload, conflict dialog | host | `ios/host/src/cloud_save.rs`, `cloud/playro_cloud.py` | `cloud-save*.txt` present; `NOSTALRE_CLOUD_UPLOAD_SECS` | yes | Settings rows (host hook) |
| `save-data` | Save export/import (`VACUUM INTO`), gear sets in `playro_loadouts` | host | `ios/host/src/save_data.rs`, `loadouts.rs`; `deck/host/src/save.rs` | host hook | n/a | Settings rows, loadouts |
| `server-rules` | The capability handshake and the rules registry (sr, phase 2 steps 1-3; steps 6-9: `F_PRS_CapsLines` adds a mod's own lines to the answer, the warper's `PRS|u|` unlocked places; `caps#page` marks a client with the Server Rules page; `F_PRS_Switch` makes an on/off rule of a file's NPCs, found by `strnpcinfo(5)` once every script is loaded). A whisper `caps` to `NPC:PRS_Rules` is answered with `PRS|h` (protocol, `playro_server`, GM), `PRS|m` (the mods), `PRS|d` (each rule's metadata), `PRS|r` (values), `PRS|e`; `set#<key>#<value>` (GM) changes a rule and every online character gets `PRS|r|<key>=<value>`. Each PlayRO script registers itself at OnInit (`F_PRS_Mod`, `F_PRS_ModCpp` for a mod that needs the C++, `F_PRS_Rule`); `F_PRS_RuleSet` is the one way a rule changes (Server Settings, the Keeper of Ages, the Satan Morroc story and the whisper). Battle flag `playro_server` (C++, 20261112; stock rAthena reads 0): `F_PRS_ModCpp` registers a C++ mod only when it is at least that mod's level | C++ + script | `npc/custom/playro/server_rules.txt` (first in `scripts_custom.append.txt`), a `PRS_Mod_*` block in each PlayRO script; battle.cpp/.hpp `playro_server`, `conf/battle/player.conf` (comment). Commit `92a043833` | none (infrastructure); `playro_server` read-only | yes | every gate (C1-C4, C6, C8, C11, C16, C21) |
| `server-settings` | The Server Settings NPC itself (Prontera 152,180; warper "More" tab): GM ≥ `$@PRS_MinGM` (99), mapreg storage, `setbattleflag` | script | `npc/custom/playro/server_settings.txt` | — | yes | none (dialog only) |
| `quest-update-event` | Script event `OnPCQuestUpdateEvent` (qh, d57o): run for the player when a quest of his is added, changed, completed or erased (quest.cpp `quest_add`, `quest_change`, `quest_delete`, `quest_update_status`); in a script it is queued until the script ends (npc_event_sub), once (the player's event queue holds 2). Used by `quest_objects.txt` | C++ | npc.hpp (`NPCE_QUEST`), npc.cpp, script.cpp/.hpp (`quest_event_name`), quest.cpp; `playro_server` 20261115. Commit `3e3b5ce3c` | none (an API) | n/a | C30 |
| `quest-var-watch` | Watched quest variables (qh, d57o; playtest: hide the variable-held quest objects too): script command `prswatchreg "<var>"{,...}` names permanent numeric character variables; `pc_setregistry` giving one a new value runs the scripts' `OnPCQuestVarEvent` for the player (queued until the running script ends; not while it or `OnPCQuestUpdateEvent` already waits; nothing while the variables load or off a map). Used by `quest_objects_watch.txt` / `quest_objects.txt` | C++ | pc.cpp (`pc_setregistry`), quest.cpp/.hpp (`quest_playro_varset`, `quest_playro_watched`), npc.hpp/.cpp (`NPCE_QUESTVAR`), script.cpp/.hpp (`questvar_event_name`, `prswatchreg`); `playro_server` 20261116. Commit `5b36cdd04` | none (an API) | n/a | C30 |

## Server C++ by commit

| Commit | Files | Mod |
|---|---|---|
| `f7be1ba14` | 3rdparty/sqlite, CMakeLists, src/common (core, sql, sql_sqlite), src/char/char.cpp, src/login/loginclif.cpp, src/map (atcommand, battle, clif, clif_packetdb, elemental, mob, pc, script, skill, status, skills/taekwon/skysun (whitespace)), src/custom/defines_post.hpp, src/tool, tools/mysql2sqlite.py, conf/*, db/*/map_cache.dat, 40 npc files | sqlite, build-paths, packet-obfuscation-off, hp-bar-all, hair-styles, gank-boss, elemental-atk-fix, local-only-conf, mvp-exp-message, homun-growth-off, nostalre-world |
| `65d858792`, `d001af9f4` | NOSTALRE.md, README.md | (docs) |
| `cfe035ab9` | conf/battle/drops.conf `item_auto_get: yes` (overridden by PlayRO) | autoloot |
| `aac1db24b` | core, showmsg | embedded-hooks |
| `eb689bee8` | battle, clif, mob | tk-mission-kills |
| `2cf84af10`, `4c23516c5` | pc, script | map-redirect |
| `713fbc2d8`, `2665b7a93` | battle, mob, script, script_constants, status | mob-numbers, maxhp-wrap-fix |
| `f14f0b1bc` | script (`instance_check_party`) | solo-party |
| `05444bd75`, `0dac985d5`, `580146096` | mob, pc, script, battle | mvp-difficulty |
| `374d7d0d7` | mob, pc (rise grace) | mvp-difficulty |
| `7b943ee9c` | skills/taekwon/mission.cpp | tk-mission-quiet |
| `e1ea8221a` | npc/kafras/functions_kafras.txt | era-kafra |
| `94c65a162` | npc/kafras/functions_kafras.txt (script data, no C++: "Use the Bank" while kafra_bank.txt is loaded and on) | kafra-bank |
| `3e3b5ce3c` | npc.hpp, npc.cpp, script.cpp/.hpp (`OnPCQuestUpdateEvent`), quest.cpp, battle (`playro_server` 20261115), conf/battle/player.conf | quest-update-event |
| `5b36cdd04` | pc (`pc_setregistry`), quest.cpp/.hpp, npc.hpp, npc.cpp, script.cpp/.hpp (`prswatchreg`, `OnPCQuestVarEvent`), battle (`playro_server` 20261116), conf/battle/player.conf | quest-var-watch |
| `940e9fb5c` | pc, script, status | mvp-restrip |
| `8ece033c9` | conf/battle/player.conf, battle, clif, pc, unit | overweight-attack |
| `7a1588630` | showmsg (the embedded log on `_WIN32`), winapi (`_MSC_VER`) | windows-build |
| `17920df49` | conf/battle/player.conf, db/re/job_basepoints.yml, db/re/job_exp.yml, battle, clif, pc, script, skill, status | rk-after, rk-cap |
| `92a043833` | battle (`playro_server`), clif, mob, conf/battle/player.conf | server-rules; tk-mission-kills (the `RA_EMBEDDED` guard lifted) |
| `be7736608` | pc (`pc_maxparameter`, `pc_taekwon_clamp_stats`), clif | rk-cap (stats to 130) |
| `54f577adc` | conf/battle/player.conf, battle (`solo_item_storage`, `solo_item_drop`, `playro_server` 20261113), pc (`pc_cart_additem`, `pc_dropitem`), storage (`storage_additem`) | solo-item-storage, solo-item-drop |
| `3378ee446` | conf/battle/player.conf, battle (`auto_identify`, `playro_server` 20261114), itemdb (`itemdb_isidentified`), pc (`pc_additem`), map (`map_addflooritem`), intif (`intif_parse_StorageReceived`) | auto-identify |

New battle config keys: `max_hair_style_male`, `max_hair_style_doram`, `taekwon_mission_kills`,
`overweight_blocks_attack`, `taekwon_ranker_after`, `taekwon_max_base_level`, `playro_server` (sr: read-only, the level of
the C++ mods; 20261113 since qs, 20261114 since id, 20261115 since qh, 20261116 since qh's variable watch), `solo_item_storage`, `solo_item_drop` (qs), `auto_identify` (id).

New script commands: `setmapredirect`, `setmapredirectcell`, `prsmvprefresh`, `prsrestrip`, `prstkrefresh`, `prswatchreg` (qh); new
`setunitdata` types `UMOB_PRS_*`. A script that calls one of them fails to load on stock rAthena. This applies to
mvp_difficulty.txt, era_keeper.txt, server_settings.txt, satan_morroc_story.txt and quest_objects_watch.txt.

## Client features that depend on the server (C1-C30)

Paths are under client/: `client/` = `client/src`, `lib/` = `lib/*/src`. **Detection today**: none of these
features asks the server. The client either reacts passively to a marker, or assumes the mod is there.

| # | Feature | Code | Server piece | Detection today | On vanilla rAthena |
|---|---|---|---|---|---|
| C1 | Journal (counters, bestiary, stats, card album) | `client/journal.rs` `journal_send` (sends `"<name> : @journal <args>"` as public chat), sync retried 3x / 15 s; `lib/game/journal/mod.rs` `PREFIX "PRJ|"`; `lib/network/handler.rs` strips `PRJ|` 0x02c1 lines | journal | `journal.synced` once `PRJ|e` arrives | **Bug:** an unknown command from a group-0 player is sent as public chat (`atcommand.cpp` `is_atcommand` returns false for group 0), so `@journal sync` shows in chat up to 3 times. A GM gets "@journal is Unknown Command." Journal stays empty |
| C2 | Save-point marker on the world map | `client/travel.rs` `world_map_route` sends `@journal save` on **every** map open, not gated on sync | journal (`PRJ|p|`) | none | Same chat leak on every world-map open |
| C3 | World-map fog, "New area discovered" | `lib/game/world_atlas/fog.rs`; `client/travel.rs` (gate `comfort.map_fog && journal.synced`) | journal, warper (`#PRW_*` seed) | `journal.synced` | Fog off (all revealed): correct |
| C4 | Achievements tab and toasts | `lib/game/journal/mod.rs` `FIRST_PLAYRO_ACHIEVEMENT = 900_000`; `journal/achievements.rs` reads `./db/import/achievement_db.yml` | achievements | id range on stock 0x0a23/0x0a24 | Empty tab (stock achievements filtered out) |
| C5 | Warper menu UI: tabs, Back row, preselected row | `lib/game/npc_dialog.rs` (`#tab#`, `#tab*#`, `#back#`, `#sel#`); `lib/ui-component/game/npc_dialog.rs` | warper | row-string markup | Harmless (no menu uses it) |
| C6 | "Take me there" routes through Warpers and closed fields | `lib/game/navigation/world.rs`, built-in `world.txt` (`ios/scripts/nav-data.py`); `route.rs` (`unlocked` always `None`); `client/travel.rs` "Talk to the Warper" | warper, closed-fields, payon-fields, eras, nostalre-world | none (data generated from PlayRO's server and compiled in) | Routes to Warpers that don't exist; the walk waits at the empty cell with no give-up. Closed-field hops end in "the portal did not take you" |
| C7 | Exits and spawns on the world map | `lib/game/world_atlas/atlas.txt` `W` lines | closed-fields, payon-fields | none | Shows exits and monsters that aren't there |
| C8 | Atlas pins and search: Warper (49), Healer (41), Appraiser, Server Settings, Keeper of Ages, Job Master, Mercenary Recruiter, Bulk Buyer Clerk, MVP room, Wise Old Woman, Wing Smith; era `A` lines | `world_atlas/atlas.txt` `N`/`A` lines; `world_map_window.rs`; `world_atlas/mod.rs` `HitKind::Warper` | the NPC scripts | none | Pins point at nothing |
| C9 | Quest pins and tracker | `client/quests.rs`; `lib/game/data_table/quest_targets.txt` (generated from the packaged server) | nostalre-world, era NPC duplicates | none | Mostly right; wrong where PlayRO moved or added NPCs |
| C10 | Item quests in the quest log | `lib/game/data_table/item_quests.txt`, `item_quest_table.rs`; `client/quests.rs` | item-quests | quest id 89000+ arrives | Silently absent |
| C11 | Taekwon Mission progress (Character page, tracker) | `client/events/skill.rs`; `lib/game/star_gladiator.rs` `MISSION_QUIET_RESULT = 120`; `lib/game/character.rs` `split_mission_id` | tk-mission-kills (`RA_EMBEDDED` only), tk-mission-quiet | result code 120; upper id bits | Total read as 100, no quiet updates. The line goes stale between uses. Same on a non-embedded build of our own fork |
| C12 | Ranker "kept" perks UI and kick chains for SG/SL; TK cap 175 | `lib/game/character.rs` `is_after_taekwon`, `ranking_kind`, "· Ranker (kept)"; `client/events/mod.rs`; `client/events/skill.rs` `fame_frame`; `lib/game/job_tables.rs` (4046/4225 → 175) | rk-after, rk-cap | own GID in the Taekwon fame list (`note_ranking`) | Correctly off. The 175 table assumes rk-cap (used only by the Super Novice prayer check) |
| C13 | Overweight attack refusal | `client/events/skill.rs` (`SKILL_FAIL_WEIGHTOVER = 9`, skill 0); `client/input_action/movement.rs`; `lib/game/inventory.rs` `AttackWeightGate` | overweight-attack | the packet (skill 0, cause 9) | Never arrives; attacks proceed: correct |
| C14 | Quiet solo party (no toast for an unasked party) | `client/events/party.rs`; `client/game_state.rs` `party_create_asked` | solo-party | unasked party-created ack | Harmless |
| C15 | Recruiter: Escape on a Next-only page | `lib/ui-component/game/npc_dialog.rs` | mercenary-recruiter | generic | Harmless |
| C16 | Auto-loot setting and filter, `/aloot` | `client/combat_feel.rs`; `ios/host/src/query.rs` → `nostalre_map_set_autoloot` | autoloot, embedded-ffi | host hook registered | Silently does nothing. No fallback to stock `@autoloot`/`@alootid` |
| C17 | Gear compare totals, target matchup, stat preview | `client/main.rs`; `ios/host/src/compare.rs`, `query.rs` | embedded-ffi | host hook | Absent (documented) |
| C18 | Movement modes B/C (direction-stream walk, default mode 3) | `client/input/move_lab.rs`; `client/events/connection.rs` (`map_on_loopback`) | embedded-ffi `nostalre_map_walk`, local-only-conf | map IP `127.*` **and** walk hook | Falls back to mode A: correct |
| C19 | Data read from the server's `db/` (item text and bonuses, skill and mob DB, spawns, combos, boss list) | `lib/game/item_db.rs`, `journal/mobs.rs` (parses `conf/import/map_conf.txt` and npc `delnpc`), `journal/cards.rs`, `client/combat_feel.rs` | the bundled server tree (all db/import files) | `./db/re/item_db_equip.yml` exists | Remote server: empty bestiary drops/spawns, weaker item text, no boss list |
| C20 | Monster HP bars at any packet version | `lib/network/solo_packets.rs` | hp-bar-all | packet arrives | Fine at packet version 20250716 |
| C21 | Map-recovery `@go prontera`, `@gstorage` | `client/config.rs` `map_recovery_command`; `client/events/mod.rs` | gm-account | none | Group-0 player: sent as public chat |
| C22 | Buying store | `client/events/buying_store.rs`, `lib/network/buying_store.rs` | buying-clerk (licences only) | stock packets | Works; licences from stock NPCs |
| C23 | `tp_bot` (test tool) | `lib/network/examples/tp_bot.rs` | gm-account (`@item`, `@cart`, `@zeny`) | none | Not a game feature |
| C24 | Journal › Items (items ever owned; their count on Stats) | `client/journal.rs` (`Reports::items`), `lib/game/journal/mod.rs` (`PRJ|i|`), `game/journal_window.rs` | journal-items | `on("journal-items")` | The page lists what is held now and says the server keeps no list |
| C25 | Drop lookup: droppers, rates, spawns, Route here (Journal › Items, the monster page, the card album; "Where it drops" on the item sheet, Items' Drops pill) | `lib/game/journal/drops.rs`, `journal/mobs.rs` (`drop_lines`), `world_atlas` (`spawn_maps`, `nearest_town`), `game/journal_window.rs`, `game/item_info_window.rs` | drop-lookup (rates); the droppers and spawns are client data | `on("drop-lookup")` | The monster book's base rates, starred ("this server does not say its rates"); hidden when the client has no monster book (a remote server without the bundled db) |
| C26 | Why an item was refused (qs): a store, cart or drop the server refuses (msg_conf 263, 264, 294 in chat) becomes a toast naming the item and why; while the rule is off, which Server Rules row allows it. The stash leaves quest items out only without `solo-item-storage` | `lib/game/item_refusal.rs`, `client/events/mod.rs` (`note_item_move`, `explain_item_refusal`), `client/events/chat.rs`; `lib/game/stash.rs` `db_facts`, `server_caps::mod_on` | solo-item-storage, solo-item-drop | `on("solo-item-storage")` / `on("solo-item-drop")` (`server_caps::SOLO_ITEM_*`) | The toast without a Server Rules pointer; the stash keeps NoStorage items in the bag, as rAthena refuses them |
| C27 | Items come identified (id): nothing in the client changes; the item list, the ground and the sheets already show what the server says. The flag `server_caps::AUTO_IDENTIFY` is there for a later hint ("take it to the Appraiser") to stay quiet while the mod is on | `lib/game/server_caps.rs` (`AUTO_IDENTIFY`) | auto-identify | `on("auto-identify")` | Equipment drops unidentified, as stock: the Appraiser or a Magnifier |
| C29 | The menu's **Bank** tile (kb): with the Kafra Storage Bell in the bag it whispers `open` to `NPC:PRS_Bank`; the server opens the bank (bw's window) or says why (`PRS|k|b|`, a toast "Can't open the bank"). The Kafras' "Use the Bank" needs nothing of the client but bw's window | `lib/game/server_caps.rs` (`KAFRA_BANK`), `lib/game/porter.rs` (`BANK_NPC`, `Line::BankRefused`), `client/porter.rs`, `lib/ui-component/menu/{mod,glass_menu}.rs` | kafra-bank | `on("kafra-bank")` and the bell in the bag | No tile: the bank at Rock Ridge's clerk only |
| C30 | Quest objects (qh): nothing to draw, the server cloaks them. A tap the server answers with nothing (fm's note) asks `NPC:PRS_QuestObj` `what#<gid>` and names the quest: "Suspicious Heap of Earth · part of Gun recycling" (`PRS|q|`, 1 s at most, titles from the client's quest table) | `lib/game/server_caps.rs` (`QUEST_OBJECTS_HIDDEN`), `lib/game/field_object.rs` (`QUEST_OBJECTS_NPC`, `parse_quest_line`, `quest_tap_note`, `TalkWatch::ask`), `client/field_objects.rs`, `client/server_caps.rs` | quest-objects-hidden | `on("quest-objects-hidden")` | Every object stands; fm's note "Nothing happens · not on its quest" |
| C31 | The minimap's warps (mw): a small red dot in a white rim for every warp of world.txt on the map (kRO paints exits into the minimap image, not always where the server has them), and kRO's painted dots with no warp covered with the colour around them (`minimap_dots.txt`, generated by `ios/scripts/minimap-warps.py`). A dot whose only warp is a mod's (`restored-warps`, `closed-fields`, `payon-fields`, the eras) is covered while that mod is off or absent, its warp mark gone and the route finder leaves the warp out | `lib/game/navigation/minimap_dots.rs` (`covers`, `warp_marks`), `lib/game/server_caps.rs` (`RESTORED_WARPS`), `lib/ui-component/game/minimap_window.rs` (`MarkerType::Warp`, `dot_covers`), `client/ui/in_game.rs` (`warp_markers`) | restored-warps, closed-fields, payon-fields, eras | `server_caps::mod_active` (shown until the server says) | Stock warps marked; the mods' painted dots covered: the map shows what works |

Server messages left in chat as they are (not parsed): for example "Warper: X unlocked." (warper.txt).

**Gated since sr (d57h).** `lib/game/src/server_caps.rs` (`ServerCaps::has`, `rule`, `gm`) from the handshake; the
client asks once a map-server session (`client/src/server_caps.rs`), and a stock server answers "target not found" (or
nothing in 10 s). Host hooks are `host.<name>` in the same table.

- C1, C2: the Journal whispers to `NPC:PRS_Journal`, and only when `has("journal")`: no `@journal` line ever, on any
  server. Without it the Stats page says "This server keeps no journal".
- C3: fog needs the sync, so it needs `journal`.
- C4: the Achievements tab is hidden without `achievements`.
- C6: the route finder uses warpers only with `warper` (until the server answers, as before); a Kafra or warper hop
  with no NPC within 5 cells after 4 s stops the walk ("there is no Warper here") instead of waiting. Step 6:
  world.txt's rows of a PlayRO script start `W@closed-fields`, `R@warper`, `D@warper`... (`ios/scripts/nav-data.py`)
  and the route finder leaves out a mod the server lacks or has switched off; only the warper places the character
  unlocked (`PRS|u|`, warper.txt) are warper destinations.
- C7, C8: atlas.txt's `A`/`W`/`S` lines and an `N` line's kind carry `@<mod>` (`tools/gen/world_atlas.py`); exits,
  spawns, pins, the search and the Warpers list hide those whose mod is absent or off.
- C9: quest_targets.txt's `Q@mod` / `S@mod` rows: the tracker's next NPC and hunt maps skip them likewise.
- "On" means: the mod is registered and its rule of the same name (`closed_fields`, `era_payon`, `healer`...), if it
  has one, is not 0 (`ServerCaps::on`).
- C12: the Taekwon's level cap is the rule `rk_cap` (99 without `rk-cap`). C13: attacks are held back for weight only
  where `overweight_attack` refuses them. C14: a party the server makes is quiet only under `solo_party`.
- Server Rules page (step 7): `lib/ui-component/src/game/server_rules_window.rs`, from `PRS|d|`/`PRS|r|`; a GM's edit
  is a whisper `set#key#value`; the handshake says `caps#page`, and the warper's More tab then drops its Server
  Settings row (the NPCs stay as shortcuts).
- C11: on a stock server (or without `tk-mission-kills`) the mission id is the monster and the total 100.
- C16: no host hook: `@autoloot` / `@alootid` only for a character the handshake says is a GM. Stock conf/groups.yml
  gives them to group 1 ("Super Player") and up, not group 0, so the design's plain fallback would leak to public chat.
- C21: `@go` (map recovery) and `@gstorage` only when the handshake says GM.
- C26 (qs): the refusal toast points at Server Rules only when the mod is there with its rule off; the stash plans
  NoStorage items into the Kafra storage only with `solo-item-storage` on.
- C24 (jx): the client reports items only with `journal-items` on. C25 (jx): it asks `drops` only with `drop-lookup`
  on; otherwise every rate is the monster book's, starred. A change of a drop-rate rule (`common` ... `treasure`) or of
  `drop_lookup` makes it ask again.

## Client-only settings (stay where they are)

All live in `config.json` (`client//client/src/config.rs` `Config`). The settings UI is
`lib/ui-component/src/menu/settings.rs`, with pages Display, Graphics, On Screen, Gameplay, Sound, Comfort, Keys
and Chat Lines.

- **Display / UI:** interface scale (`dpi_scale`), fullscreen, resolution, frame cap, iOS 60 fps, render scale, FPS
  overlay, portrait, HUD layout and `ios_hud_*`, minimap zoom, quest tracker, hotkey rows.
- **Graphics:** DisplayOptions, GraphicsSettings, Looks (lighting, bloom, grade, shadows, sprite edges), fog, skill
  effects, damage skin, filtering and upscale, boss/weapon auras, accessibility bars.
- **Audio:** BGM/SFX volume and enable, stereo, play when unfocused.
- **Comfort:** text size, palette, screen filter, pad map, hold/toggle, chill attack, `map_fog` (needs journal for
  any effect).
- **Combat feel / loot:** hit-stop, shake, haptics, loot beam, loot filter/list, boss warning, `auto_loot` (needs
  the autoloot host hook).
- **Controls:** keybindings, emotion keys, shortcut commands, cursor snap, iOS input mode, pad swap, stick, camera,
  move mode (`move_lab_mode`, B/C need the walk hook).
- **Inventory / social:** bag and storage sort/filter/grid, junk, favourites, stash prefs, item amount question,
  refuse trade/party.
- **Login / host:** login servers, solo auto-login, saved id, GRF paths, data dir, BGM path, admin ids,
  `map_recovery_command`.
- **Host-provided rows:** Cloud save, Save data (present only when the host registers the hook).

## To run this client on another rAthena server

**Required** (the client works without anything else):
- rAthena at or near `d4b8e7b8f` with `PACKETVER` 20250716 and packet obfuscation off (`packet-obfuscation-off`):
  the client does not obfuscate.
- A map server reachable at the IP the char server announces.

Everything else is optional. Without it the dependent features go dark: the client whispers `caps` to
`NPC:PRS_Rules` and turns on only what `server_rules.txt` lists (sr), routes, exits, pins and quest pins included.
`ios/scripts/server-mods-check.py --stock` lists the PlayRO scripts that need PlayRO's C++ (era_keeper,
mvp_difficulty, satan_morroc_story, server_settings: they fail to load on stock C++); server_rules.txt and
journal.txt load anywhere.

**Optional, by what it gives the client:**

| To get | Install |
|---|---|
| The handshake itself (needed for every row below) | `server_rules.txt`, first of the PlayRO scripts (script only; stock C++ is fine: then `playro_server` reads 0 and no C++ mod is advertised) |
| Journal, bestiary, stats, map fog, PlayRO achievements | `journal.txt` + `db/import/achievement_db.yml` (script only; stock C++ is fine) |
| Warper UI, warper routes, warper pins | `warper.txt` + `warp_destinations.txt` (script only) |
| Correct routes and world-map exits | `closed_fields.txt`, `payon_fields.txt` + the `moc_fild*` lines of `map_conf.append.txt` (script/conf only) |
| Geffen Dungeon B4 from B3, Yggdrasil Tree from Umbala Dungeon 2 (the minimaps' painted stairs) | `restored_warps.txt` (script only; stock C++ is fine) |
| Item quests in the log | `item_quests.conf` + `item_quests/` + `db/import/quest_db.yml` |
| Overweight attack refusal | `overweight-attack` C++ (`8ece033c9`) |
| Ranker kept / Taekwon 175 | `rk-after`, `rk-cap` C++ (`17920df49`) + db/re edits |
| Taekwon Mission progress | `tk-mission-kills` C++, built with `RA_EMBEDDED` (or with that guard lifted) |
| MVP difficulty, eras, Satan Morroc story | PlayRO C++ (`map-redirect`, `mvp-difficulty`, `mob-numbers`, `mvp-restrip`) + their scripts |
| Auto-loot, gear compare, stat preview, movement B/C | Only in-process (the host's FFI into `ios/servers/*.cpp`); not available on a remote server |
| Quest and starter items into the Kafra storage and the cart; NoDrop items dropped | `solo-item-storage`, `solo-item-drop` C++ (`54f577adc`) + `solo_items.txt` (it registers the rules only on that C++) |
| Items come identified (drops, rewards; the bag, cart and storage at login) | `auto-identify` C++ (`3378ee446`) + `auto_identify.txt` (it registers the rule only on that C++) |
| The Kafra storage anywhere and the porter (the bells, the Kafra Porter Office) | `kafra_porter.txt` + the 23647 / 23648 entries of `db/import/item_db.yml` (script only; stock C++ is fine) |
| The bank at every Kafra and by the Storage Bell (the menu's Bank tile) | `kafra_bank.txt` (after `kafra_porter.txt`) + the server commit `94c65a162` (functions_kafras.txt's entry; script data only, stock C++ is fine). Without the commit the Kafras show no entry; the bell's Bank still works |
| Quest objects hidden off their quest (the heaps, traces and marks; the tap's note names the quest) | `quest_objects_data.txt` + `quest_objects.txt` (script only; stock C++ loads them: then objects are checked at map loads only) + the `quest-update-event` C++ (`3e3b5ce3c`) to follow quest changes at once, and `quest_objects_watch.txt` + the `quest-var-watch` C++ (`5b36cdd04`) for the objects held by a variable (without them those stand) |
| Items page, server-true drop rates in the lookup | `journal.txt` (rules `journal_items`, `drop_lookup`; script only) |
| Bestiary drops and spawns, item text, boss list | the server's `db/` and `npc/` in the client's working directory (or `NOSTALRE_ITEM_DB_DIR`) |
| Pure server-side conveniences (rates, death penalty, healer, appraiser, card remover, recruiter, job master, reset master, MVP room, buying clerk, Wing Smith, Christmas, solo party) | the matching script; no client dependency beyond atlas pins |
