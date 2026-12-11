#!/usr/bin/env python3
"""d56c: English quest titles for the client, from the quest db the server loads.

The English translation's data/questid2display.txt still has Korean titles (and summaries) for hundreds of quests
the server can give (12416 "에밀리와 계약" = Contract with Emily), and lacks others. rAthena's quest db has an English
title for every quest it knows. This writes them, one `id|title` a line, to the client's

  client/lib/game/src/data_table/quest_titles.txt

(compiled in; quest_display_table.rs uses a title from it wherever questid2display's is Korean or missing).
Sources, as the map server reads them: server/db/re/quest_db.yml, then ios/server-data/db/import/quest_db.yml
(ours, read after re/: it wins).

wl: a third field, `id|title|step`: a short English step for the tracker and the Quests window where the
translation has no English summary (1,187 of the server's quests after d56c), made from the quest db's objectives
(Targets: "Hunt 10 Poring", "Defeat 30 Brute monsters in Payon Cave"; Drops: "Collect Jellopy from Poring") and,
with none, who moves it on (the client's quest_targets.txt, nav-data.py: "Talk to Emily in Prontera Field 05";
"Go to the marked spot in Mora"; a quest with only a time limit: "Wait for the time limit"). Names: mob_db and
item_db (re/ and import/), map names from the English data's mapnametable.txt (QUEST_TITLES_MAPNAMES, default
build/english/game-data/data/mapnametable.txt; the map id without it).

Run from the project root: python3 ios/scripts/quest-titles.py
QUEST_TITLES_CLIENT=<client checkout>: write there (a worktree) instead of client (quest_targets.txt is
read from there too).
"""

import os
import re
import sys

import yaml

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
CLIENT = os.environ.get("QUEST_TITLES_CLIENT") or os.path.join(ROOT, "client")
DB = [os.path.join(ROOT, "server", "db", d) for d in ("re", "import")] + [
    os.path.join(ROOT, "ios", "server-data", "db", "import")]
MAPNAMES = os.environ.get("QUEST_TITLES_MAPNAMES") or os.path.join(ROOT, "build", "english", "game-data", "data",
                                                                    "mapnametable.txt")
TARGETS = os.path.join(CLIENT, "lib", "game", "src", "data_table", "quest_targets.txt")
ENGLISH_DISPLAY = os.path.join(ROOT, "build", "english", "game-data", "data", "questid2display.txt")
SOURCES = [
    os.path.join(ROOT, "server", "db", "re", "quest_db.yml"),
    os.path.join(ROOT, "ios", "server-data", "db", "import", "quest_db.yml"),
]
OUT = os.path.join(CLIENT, "lib", "game", "src", "data_table", "quest_titles.txt")
HANGUL = re.compile(r"[ᄀ-ᇿ㄰-㆏가-힯]")


def names_from(files, key):
    """AegisName -> Name over rAthena's yml dbs (later files win)"""
    out = {}
    for path in files:
        if not os.path.exists(path):
            continue
        aegis = None
        for line in open(path, encoding="utf-8", errors="replace"):
            m = re.match(r"\s+AegisName:\s*(\S+)", line)
            if m:
                aegis = m.group(1).strip().strip('"')
                continue
            m = re.match(r"\s+Name:\s*(.+)", line)
            if m and aegis:
                out[aegis.upper()] = m.group(1).strip().strip('"')
                aegis = None
    return out


def map_names():
    out = {}
    if os.path.exists(MAPNAMES):
        for line in open(MAPNAMES, encoding="euc-kr", errors="replace"):
            f = line.strip().split("#")
            if len(f) >= 2 and f[0].lower().endswith(".rsw") and f[1].strip() and not HANGUL.search(f[1]):
                # "Izlude, the Satellite City" -> "Izlude"
                out[f[0][:-4].lower()] = f[1].split(",")[0].strip()
    return out


def quest_npcs():
    """id -> the NPC that moves it on (quest_targets.txt: changes/completes, else checks, else gives): (map, name)"""
    best = {}
    if not os.path.exists(TARGETS):
        return best
    rank = {"c": 0, "k": 1, "s": 2}
    for line in open(TARGETS, encoding="utf-8"):
        f = line.rstrip("\n").split(" ", 6)
        if len(f) == 7 and f[0] == "Q":
            # (the scripts' names are read as latin-1: an EUC-KR mark after a name, "Cleaning Robot ¥Ø", goes)
            qid, role, mp = int(f[1]), f[2], f[3]
            name = re.sub(r"\s*[^\x20-\x7e]+.*$", "", f[6]).strip()
            if name and (qid not in best or rank.get(role, 3) < best[qid][0]):
                best[qid] = (rank.get(role, 3), mp, name)
    return {q: (mp, name) for q, (_, mp, name) in best.items()}


# nav-data.py's names for hidden-name NPCs that are things, not people: "Check the Glowing Light"
THINGS = {"Treasure Chest", "Rope Pile", "Crack in the Wall", "Glowing Light", "Robot", "Guild Flag", "Broken Beta",
          "Soil", "Notice Board", "Traces", "Box"}


def humanize(aegis):
    return aegis.replace("_", " ").title()


def step_of(q, mobs, items, maps, npcs):
    """A short English step from the quest db's objectives, else who moves it on"""
    def mob(a):
        name = mobs.get(str(a).upper()) or str(a)
        # a db name left as its AegisName (MD_PRI_DRAGON_1): words
        return humanize(name) if re.fullmatch(r"[A-Z0-9_]+", name) and "_" in name else name

    def where(m):
        return maps.get(str(m).lower(), "")

    def at(m):
        w = where(m)
        for inside in ("Inside of ", "Inside "):
            if w.startswith(inside):
                return f" inside {w[len(inside):]}"
        return f" in {w}" if w else ""

    parts = []
    hunts = []
    for t in q.get("Targets") or []:
        n = int(t.get("Count") or 0)
        place = str(t.get("MapName") or (where(t["Location"]) if t.get("Location") else "")).split(",")[0].strip()
        if t.get("Mob"):
            hunts.append(f"{n} {mob(t['Mob'])}" if n > 1 else mob(t["Mob"]))
            if place:
                hunts[-1] += f" in {place}"
            continue
        kind = " ".join(str(t[k]) for k in ("Size", "Element", "Race") if t.get(k) and str(t[k]).lower() != "all")
        lv = ""
        if t.get("MinLevel") or t.get("MaxLevel"):
            lv = f" Lv {t.get('MinLevel') or 1}-{t['MaxLevel']}" if t.get("MaxLevel") else f" Lv {t['MinLevel']}+"
        what = f"{n} {kind + ' ' if kind else ''}monsters{lv}" if n > 1 else f"a {kind + ' ' if kind else ''}monster{lv}"
        parts.append(f"Defeat {what}" + (f" in {place}" if place else ""))
    if hunts:
        parts.insert(0, "Hunt " + ", ".join(hunts[:3]) + (", ..." if len(hunts) > 3 else ""))
    drops = []
    for d in q.get("Drops") or []:
        item = items.get(str(d.get("Item", "")).upper()) or humanize(str(d.get("Item", "")))
        n = int(d.get("Count") or 1)
        src = d.get("Mob")
        drops.append((f"{n} {item}" if n > 1 else item) + (f" from {mob(src)}" if src and str(src) != "0" else ""))
    if drops:
        parts.append("Collect " + ", ".join(drops[:2]) + (", ..." if len(drops) > 2 else ""))
    npc = npcs.get(int(q["Id"]))
    if not parts and npc:
        mp, name = npc
        if name == "Marked Spot":
            parts.append(f"Go to the marked spot{at(mp)}")
        elif name in THINGS:
            parts.append(f"Check the {name}{at(mp)}")
        else:
            parts.append(f"Talk to {name}{at(mp)}")
    elif parts and npc and npc[1] != "Marked Spot" and npc[1] not in THINGS:
        parts.append(f"then see {npc[1]}")
    if not parts and q.get("TimeLimit"):
        parts.append("Wait for the time limit")
    # "Hunt Heart Hunter Ebel, collect High Class Tea from Heart Hunter Ebel, then see ..."
    step = ", ".join(p if i == 0 else p[0].lower() + p[1:] for i, p in enumerate(parts))
    step = step[0].upper() + step[1:] if step else ""
    return step.replace("|", "/")


def english_summaries():
    """The ids whose summary in the English data has an English line (d56c drops the Hangul ones)"""
    have = set()
    if not os.path.exists(ENGLISH_DISPLAY):
        return None
    text = open(ENGLISH_DISPLAY, encoding="euc-kr", errors="replace").read()
    body = "\n".join(l for l in text.splitlines() if not l.lstrip().startswith("//"))
    tok = body.split("#")
    for i in range(0, len(tok) - 5, 6):
        try:
            qid = int(tok[i].strip())
        except ValueError:
            continue
        lines = [re.sub(r"\^[0-9A-Fa-f]{6}", "", l).strip() for l in tok[i + 4].splitlines()]
        if any(l and not HANGUL.search(l) for l in lines):
            have.add(qid)
    return have


def main():
    titles = {}
    steps = {}
    mobs = names_from([os.path.join(d, "mob_db.yml") for d in DB], "mob")
    items = names_from([os.path.join(d, f) for d in DB for f in ("item_db.yml", "item_db_equip.yml", "item_db_etc.yml",
                                                                 "item_db_usable.yml")], "item")
    maps = map_names()
    npcs = quest_npcs()
    for path in SOURCES:
        body = (yaml.safe_load(open(path, encoding="utf-8")) or {}).get("Body") or []
        for q in body:
            title = str(q.get("Title") or "").strip()
            if "Id" in q and title and not HANGUL.search(title) and "|" not in title:
                titles[int(q["Id"])] = title
            if "Id" in q:
                steps[int(q["Id"])] = step_of(q, mobs, items, maps, npcs)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write("# PlayRO d56c: English quest titles (id|title) from rAthena's quest db (db/re/ + our db/import/).\n")
        f.write("# wl: id|title|step: a step from the quest db's objectives (or who moves it on) for a quest whose\n")
        f.write("# English summary is missing.\n")
        f.write("# GENERATED by ios/scripts/quest-titles.py (PlayRO repo); do not edit.\n")
        for qid in sorted(set(titles) | {q for q, s in steps.items() if s}):
            step = steps.get(qid, "")
            f.write(f"{qid}|{titles.get(qid, '')}" + (f"|{step}" if step else "") + "\n")
    print(f"{len(titles)} titles, {sum(1 for s in steps.values() if s)} steps -> {OUT}", file=sys.stderr)
    have = english_summaries()
    if have is not None:
        bare = [q for q in steps if q not in have]
        print(f"of the server's {len(steps)} quests, {len(bare)} have no English summary; "
              f"{sum(1 for q in bare if steps[q])} of those get a step, {sum(1 for q in bare if not steps[q])} none",
              file=sys.stderr)


if __name__ == "__main__":
    main()
