#!/usr/bin/env python3
"""PlayRO d57: checks that every map the client can show by its id has an English name. The maps: every map the
packaged server loads (rAthena conf/maps_athena.conf + ios/server-data/map_conf.append.txt) and every map in the
client's compiled tables (navigation world.txt, the world atlas, quest_targets.txt, item_quests.txt). The names:
build/english's mapnametable.txt (ROenglishRE) plus ios/assets/extra-data/data/playro/mapnametable.txt (read after
it, as the client does). Prints the counts and every map without a name (or with a Hangul one); exit 1 if any.
Usage: map-names-check.py [CLIENT_CHECKOUT]   (default client)"""
import os
import re
import sys

P = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
C = os.path.join(sys.argv[1] if len(sys.argv) > 1 else os.path.join(P, "client"), "lib/game/src")


def key(m):
    m = m.strip().lower()
    for e in (".rsw", ".gat", ".gnd"):
        if m.endswith(e):
            m = m[:-4]
    return m


names = {}
alpha = {}  # sd: rows of the English table's "// Alpha Maps." section (kRO's alpha-era names), which come after a
            # map's own row and win (the client reads rows in order): moc_fild01-04 "Morroc Field"
for f in ("build/english/game-data/data/mapnametable.txt", "ios/assets/extra-data/data/playro/mapnametable.txt"):
    section = None
    for line in open(os.path.join(P, f), "rb").read().decode("cp949", "replace").splitlines():
        if line.startswith("//") and f.startswith("build/"):
            section = line.strip() if line.strip() else section
        p = line.strip().split("#")
        if len(p) > 1 and p[0] and not p[0].startswith("//") and p[1].strip():
            if f.startswith("build/") and section == "// Alpha Maps." and key(p[0]) in names:
                alpha[key(p[0])] = (names[key(p[0])], p[1].strip())
            names[key(p[0])] = p[1].strip()

maps = {}
for f in ("server/conf/maps_athena.conf", "ios/server-data/map_conf.append.txt"):
    for line in open(os.path.join(P, f), errors="replace"):
        m = re.match(r"\s*map:\s*(\S+)", line)
        if m:
            maps.setdefault(key(m.group(1)), "server")
for f, kinds in (("navigation/world.txt", {"M": 1}), ("world_atlas/atlas.txt", {"M": 1, "E": 1}),
                 ("data_table/quest_targets.txt", {"Q": 3, "S": 2})):
    for line in open(os.path.join(C, f)):
        p = line.split()
        if p and p[0] in kinds and len(p) > kinds[p[0]]:
            maps.setdefault(key(p[kinds[p[0]]]), f)
for line in open(os.path.join(C, "data_table/item_quests.txt")):
    p = line.split("|")
    if not line.startswith("//") and len(p) > 2:
        maps.setdefault(key(p[1]), "item_quests.txt")

hangul = re.compile("[가-힣]")
bad = sorted(m for m in maps if m not in names or hangul.search(names[m]))
print(f"maps the client can show: {len(maps)}; with an English name: {len(maps) - len(bad)}; without: {len(bad)}")
for m in bad:
    print(f"  {m} ({maps[m]}): {names.get(m, 'no name')}")
# sd: an "Alpha Maps" row overriding a loaded map's own name, not set right by PlayRO's table
over = sorted(m for m in maps if m in alpha and names[m] == alpha[m][1] != alpha[m][0])
print(f"maps an Alpha Maps row renames: {len(over)}")
for m in over:
    print(f"  {m}: {alpha[m][1]!r} over its own {alpha[m][0]!r}")
sys.exit(1 if bad or over else 0)
