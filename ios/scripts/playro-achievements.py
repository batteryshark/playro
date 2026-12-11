#!/usr/bin/env python3
"""mF (Goals): PlayRO's achievements, written as rAthena's db/import/achievement_db.yml (ids 900000 and up).

  playro-achievements.py            writes ios/server-data/db/import/achievement_db.yml

The map server reads the file after db/re/achievement_db.yml (kRO's own stay as they are). The client's Journal
(lib/game/src/journal) reads the same file for the names, and two comment lines under each entry that rAthena
skips: `# desc: <text>` (what to do) and `# goal: <stat> <n>` (the Journal's progress bar, from the journal's
counters: kills kinds mvps maps zeny_earned cards sets minutes walk base job zeny refine).

Who completes what:
  rAthena itself: Goal_Level (levels), Job_Change (jobs), Get_Zeny (zeny held), Enchant_Success (refines),
                  Battle (each MVP's first kill: Targets Mob)
  npc/custom/playro/journal.txt (achievementcomplete): every entry with no Group (kills, kinds, first MVP,
                  deaths, maps and towns, zeny earned, cards and sets, time played, distance walked)

The id's thousands say the Journal's category: 900 Battle, 901 Growth, 902 Jobs, 903 MVPs, 904 Explorer,
905 Wealth, 906 Smithing, 907 Cards, 908 Life.
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
RATHENA = os.path.join(ROOT, "server")
SERVER_DATA = os.path.join(ROOT, "ios", "server-data")
OUT = os.path.join(SERVER_DATA, "db", "import", "achievement_db.yml")

MOB = re.compile(r"^([A-Za-z0-9_@-]+),\d+,\d+(?:,\d+,\d+)?\t(?:monster|boss_monster|miniboss_monster)\t[^\t]*\t(\d+),(\d+)")

# the towns the Explorer tab names, in the order it lists them (map, display name)
TOWNS = [
    ("prontera", "Prontera"), ("izlude", "Izlude"), ("geffen", "Geffen"), ("payon", "Payon"),
    ("morocc", "Morroc"), ("alberta", "Alberta"), ("aldebaran", "Al De Baran"), ("yuno", "Juno"),
    ("comodo", "Comodo"), ("umbala", "Umbala"), ("niflheim", "Niflheim"), ("amatsu", "Amatsu"),
    ("gonryun", "Kunlun"), ("louyang", "Louyang"), ("ayothaya", "Ayothaya"), ("einbroch", "Einbroch"),
    ("lighthalzen", "Lighthalzen"), ("hugel", "Hugel"), ("rachel", "Rachel"), ("veins", "Veins"),
    ("moscovia", "Moscovia"),
]


def loaded_spawn_files():
    """npc files with monster lines the map server loads: upstream's scripts_main.conf tree and ours"""
    seen, files = set(), []

    def conf(base, path):
        full = os.path.join(base, path)
        if full in seen or not os.path.exists(full):
            return
        seen.add(full)
        for line in open(full, encoding="latin-1"):
            line = line.split("//")[0].strip()
            if line.startswith("import:"):
                conf(base, line.split(":", 1)[1].strip())
            elif line.startswith("npc:"):
                f = os.path.join(base, line.split(":", 1)[1].strip())
                if f not in files:
                    files.append(f)
            elif line.startswith("delnpc:"):
                f = os.path.join(base, line.split(":", 1)[1].strip())
                if f in files:
                    files.remove(f)

    conf(RATHENA, "npc/re/scripts_main.conf")
    # ours: map_conf.append.txt and scripts_custom.append.txt name npc/custom/playro/... (the app's server/npc)
    for line in [l for name in ("map_conf.append.txt", "scripts_custom.append.txt")
                 for l in open(os.path.join(SERVER_DATA, name), encoding="latin-1")]:
        line = line.split("//")[0].strip()
        if line.startswith("npc:"):
            rel = line.split(":", 1)[1].strip()
            f = os.path.join(SERVER_DATA, rel)
            if os.path.exists(f):
                files.append(f)
    return files


def spawned_mob_ids(files):
    ids = set()
    for f in files:
        comment = False
        for line in open(f, encoding="latin-1"):
            s = line.rstrip("\n")
            if comment:
                if "*/" in s:
                    comment, s = False, s.split("*/", 1)[1]
                else:
                    continue
            if s.lstrip().startswith("/*") and "*/" not in s:
                comment = True
                continue
            m = MOB.match(s)
            if m:
                ids.add(int(m.group(2)))
    return ids


def mvps():
    """(id, aegis name, name) of each MVP (MvpExp) the map server spawns, by id"""
    out, cur = [], {}
    for line in open(os.path.join(RATHENA, "db", "re", "mob_db.yml"), encoding="utf-8"):
        if line.startswith("  - Id: "):
            if cur.get("mvp"):
                out.append((cur["id"], cur["aegis"], cur["name"]))
            cur = {"id": int(line.split(":")[1])}
        elif line.startswith("    AegisName: "):
            cur["aegis"] = line.split(":", 1)[1].strip()
        elif line.startswith("    Name: "):
            cur["name"] = line.split(":", 1)[1].strip().strip('"')
        elif line.startswith("    MvpExp: "):
            cur["mvp"] = int(line.split(":")[1]) > 0
    if cur.get("mvp"):
        out.append((cur["id"], cur["aegis"], cur["name"]))
    spawned = spawned_mob_ids(loaded_spawn_files())
    seen_names, kept = set(), []
    for mid, aegis, name in sorted(out):
        if mid not in spawned or name in seen_names:
            continue
        seen_names.add(name)
        kept.append((mid, aegis, name))
    return kept


def entry(lines, aid, name, desc, goal=None, group=None, condition=None, targets=None, score=10):
    lines.append(f"  - Id: {aid}")
    if group:
        lines.append(f"    Group: {group}")
    lines.append(f'    Name: "{name}"')
    lines.append(f"    # desc: {desc}")
    if goal:
        lines.append(f"    # goal: {goal}")
    if targets:
        lines.append("    Targets:")
        for i, (mob, count) in enumerate(targets):
            lines.append(f"      - Id: {i}")
            lines.append(f"        Mob: {mob}")
            lines.append(f"        Count: {count}")
    if condition:
        lines.append(f'    Condition: " {condition} "')
    lines.append(f"    Score: {score}")


def build():
    L = []
    # 900 Battle (journal.txt)
    entry(L, 900001, "First Blood", "Defeat your first monster.", "kills 1")
    entry(L, 900002, "Hunter", "Defeat 100 monsters.", "kills 100")
    entry(L, 900003, "Slayer", "Defeat 1,000 monsters.", "kills 1000", score=20)
    entry(L, 900004, "Exterminator", "Defeat 10,000 monsters.", "kills 10000", score=40)
    entry(L, 900005, "Naturalist", "Defeat 25 kinds of monsters.", "kinds 25")
    entry(L, 900006, "Monster Scholar", "Defeat 100 kinds of monsters.", "kinds 100", score=20)
    entry(L, 900007, "Monster Encyclopedia", "Defeat 250 kinds of monsters.", "kinds 250", score=40)
    entry(L, 900008, "Nobody's Perfect", "Fall in battle for the first time.", "deaths 1", score=5)
    entry(L, 900010, "Giant Slayer", "Defeat your first MVP.", "mvps 1", score=20)
    entry(L, 900011, "MVP Hunter", "Defeat 10 different MVPs.", "mvps 10", score=40)
    entry(L, 900012, "MVP Legend", "Defeat 25 different MVPs.", "mvps 25", score=80)
    # 901 Growth (rAthena: Goal_Level, at each level up and at login)
    for n, lv in enumerate([10, 20, 30, 40, 50, 60, 70, 80, 90, 99]):
        entry(L, 901001 + n, f"Base Level {lv}", f"Reach base level {lv}.", f"base {lv}", "Goal_Level",
              f"BaseLevel >= {lv}", score=10 if lv < 50 else 20)
    for n, lv in enumerate([10, 40, 50, 70]):
        entry(L, 901020 + n, f"Job Level {lv}", f"Reach job level {lv}.", f"job {lv}", "Goal_Level", f"JobLevel >= {lv}")
    # 902 Jobs (rAthena: Job_Change, at each job change and at login)
    entry(L, 902001, "A Path Chosen", "Leave the Novice behind: change to a first job.", None, "Job_Change",
          "Class != Job_Novice && Class != Job_Novice_High && Class != Job_Baby")
    entry(L, 902002, "Second Wind", "Change to a second job.", None, "Job_Change", "(eaclass() & EAJL_2) != 0", score=20)
    entry(L, 902003, "Reborn", "Be reborn as a High Novice.", None, "Job_Change", "(eaclass() & EAJL_UPPER) != 0", score=40)
    entry(L, 902004, "Transcendent", "Change to a transcendent second job.", None, "Job_Change",
          "(eaclass() & EAJL_UPPER) != 0 && (eaclass() & EAJL_2) != 0", score=40)
    entry(L, 902005, "Third Time Lucky", "Change to a third job.", None, "Job_Change", "(eaclass() & EAJL_THIRD) != 0", score=80)
    # 903 MVPs (rAthena: Battle, each MVP's first kill)
    for n, (mid, aegis, name) in enumerate(mvps()):
        entry(L, 903001 + n, name, f"Defeat {name}.", None, "Battle", targets=[(aegis, 1)], score=20)
    # 904 Explorer (journal.txt, from the maps the client reports)
    for n, (_, town) in enumerate(TOWNS):
        entry(L, 904001 + n, f"Visit {town}", f"Set foot in {town}.", None, score=5)
    for n, k in enumerate([10, 50, 100, 200]):
        entry(L, 904100 + n, f"Wanderer {k}" if k < 100 else f"Cartographer {k}", f"Visit {k} different maps.", f"maps {k}",
              score=10 if k < 100 else 20)
    # 905 Wealth: zeny held (rAthena: Get_Zeny, ARG0 the zeny after a gain) and earned (journal.txt)
    for n, (z, label) in enumerate([(100000, "100,000"), (1000000, "1,000,000"), (10000000, "10,000,000")]):
        entry(L, 905001 + n, f"Nest Egg {n + 1}", f"Hold {label} zeny at once.", f"zeny {z}", "Get_Zeny", f"ARG0 >= {z}",
              score=10 * (n + 1))
    for n, (z, label) in enumerate([(1000000, "1,000,000"), (10000000, "10,000,000"), (100000000, "100,000,000")]):
        entry(L, 905010 + n, f"Merchant Prince {n + 1}", f"Earn {label} zeny in all.", f"zeny_earned {z}", score=10 * (n + 1))
    # 906 Smithing (rAthena: Enchant_Success, ARG1 the refine reached)
    for n, lv in enumerate([5, 7, 9, 10]):
        entry(L, 906001 + n, f"Refined +{lv}", f"Refine an item to +{lv}.", None, "Enchant_Success", f"ARG1 >= {lv}",
              score=10 if lv < 9 else 20)
    # 907 Cards (journal.txt, from the cards the client reports and the sets it finds complete)
    entry(L, 907001, "Collector", "Own your first card.", "cards 1")
    entry(L, 907002, "Card Album", "Collect 10 different cards.", "cards 10")
    entry(L, 907003, "Card Archive", "Collect 50 different cards.", "cards 50", score=20)
    entry(L, 907004, "Card Museum", "Collect 150 different cards.", "cards 150", score=40)
    entry(L, 907010, "Matching Set", "Collect every card of a card set.", "sets 1", score=20)
    entry(L, 907011, "Set Master", "Collect every card of 5 card sets.", "sets 5", score=40)
    # 908 Life (journal.txt)
    for n, (h, label) in enumerate([(1, "1 hour"), (10, "10 hours"), (50, "50 hours"), (100, "100 hours")]):
        entry(L, 908001 + n, f"Adventurer's Log {n + 1}", f"Play for {label}.", f"minutes {h * 60}", score=5 * (n + 1))
    for n, (c, label) in enumerate([(1000, "1,000"), (10000, "10,000"), (100000, "100,000")]):
        entry(L, 908010 + n, f"Long Walk {n + 1}", f"Walk {label} cells.", f"walk {c}", score=10 * (n + 1))
    head = [
        "# PlayRO mF (Goals): our achievements, read after db/re/achievement_db.yml. Generated by",
        "# ios/scripts/playro-achievements.py: edit that, not this file. The Journal reads the `# desc:` and",
        "# `# goal:` comments (rAthena skips them).",
        "",
        "Header:",
        "  Type: ACHIEVEMENT_DB",
        "  Version: 2",
        "",
        "Body:",
    ]
    return "\n".join(head + L) + "\n"


def main():
    text = build()
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(text)
    n = text.count("\n  - Id: ")
    m = text.count("\n  - Id: 903")
    print(f"wrote {OUT}: {n} achievements ({m} MVPs)")


if __name__ == "__main__":
    sys.exit(main())
