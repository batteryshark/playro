#!/usr/bin/env python3
"""PlayRO mD (Wayfinding): the client's travel data, from the server the app ships.

Reads a packaged rAthena server tree (default build/app-sim/nostalRE.app/server: the npc files it loads, its map
caches and map list) and writes two tables into a client checkout:

  lib/game/src/navigation/world.txt   the map graph for the route finder (lib/game/src/navigation/route.rs):
      M map w h                         a map the server loads (cell size)
      W map x y comp tomap tx ty tocomp cx cy xs ys   a warp portal: walk onto (x,y) on map (walk area comp) and
                                        arrive at (tx,ty) on tomap (comp); rt: the warp fires on any cell of
                                        cx-xs..cx+xs, cy-ys..cy+ys (its npc line's centre and span)
      K map x y comp tomap tx ty tocomp zeny label   a Kafra's teleport service (talk at x,y; label is its row)
      R map x y comp                    a PlayRO warper (npc/custom/playro/warper.txt)
    sr: a row a PlayRO server mod puts there starts `<tag>@<mod>` (W@closed-fields, R@warper, D@warper...;
    docs/SERVER-MODS.md's ids): the client leaves it out on a server whose capability handshake lacks the mod
      D map x y comp cat [group|]label  a warper destination (cat 0 town, 1 field, 2 dungeon); wg: a field's or
                                        dungeon's group when the warper lists it as one ("Glast Heim|Castle 1")
    comp: the cell's walk area on its map, numbered per map (4-connected walkable cells; -1 not walkable)
  lib/game/src/data_table/quest_targets.txt   who moves each quest on, and where monsters live:
      Q id role map x y name            role s: sets the quest, c: changes / completes it, k: checks it
      S mob map count                   a monster's spawns on a map (normal and boss lines, summed)
    sr: Q@mod / S@mod the same way (an NPC or a spawn only a PlayRO script adds)

Usage: python3 ios/scripts/nav-data.py [SERVER_DIR] [CLIENT_DIR]   (CLIENT_DIR default client)
"""

import os
import re
import struct
import sys
import zlib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
SERVER = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "build", "app-sim", "nostalRE.app", "server")
CLIENT = sys.argv[2] if len(sys.argv) > 2 else os.path.join(ROOT, "client")

# --- the npc files the map server loads, in order (rAthena's npc: / import: / delnpc: lines; Renewal)


def conf_files(path, out, seen):
    full = os.path.join(SERVER, path)
    if path in seen or not os.path.exists(full):
        return
    seen.add(path)
    for line in open(full, encoding="latin-1"):
        line = line.split("//")[0].strip()
        m = re.match(r"^(npc|import|delnpc|map)\s*:\s*(\S+)", line)
        if not m:
            continue
        kind, arg = m.groups()
        if kind == "npc":
            out.append(arg)
        elif kind == "delnpc":
            out[:] = [f for f in out if f != arg]
        elif kind == "import":
            conf_files(arg, out, seen)
        elif kind == "map":
            MAPS_LOADED.add(arg)


MAPS_LOADED = set()
FILES = []
conf_files("conf/maps_athena.conf", [], set())
conf_files("conf/import/map_conf.txt", FILES, set())
conf_files("npc/re/scripts_main.conf", FILES, set())

# --- cells: the map caches (db/map_cache.dat, db/re/ wins, db/import/ wins over both)

CACHE = {}
for p in ("db/map_cache.dat", "db/re/map_cache.dat", "db/import/map_cache.dat"):
    full = os.path.join(SERVER, p)
    if not os.path.exists(full):
        continue
    data = open(full, "rb").read()
    count = struct.unpack_from("<H", data, 4)[0]
    off = 8
    for _ in range(count):
        name = data[off:off + 12].split(b"\0")[0].decode()
        xs, ys, length = struct.unpack_from("<hhi", data, off + 12)
        off += 20
        CACHE[name] = (xs, ys, data[off:off + length])
        off += length

GRIDS = {}


class Grid:
    """A map's walkable cells and their walk areas (row runs joined across rows: union-find)"""

    def __init__(self, name):
        xs, ys, blob = CACHE[name]
        cells = zlib.decompress(blob)
        self.w, self.h = xs, ys
        self.cells = cells
        parent = []

        def find(a):
            while parent[a] != a:
                parent[a] = parent[parent[a]]
                a = parent[a]
            return a

        rows = []
        for y in range(ys):
            row = cells[y * xs:(y + 1) * xs]
            runs = []
            x = 0
            while x < xs:
                if row[x] in (0, 3):
                    s = x
                    while x < xs and row[x] in (0, 3):
                        x += 1
                    parent.append(len(parent))
                    runs.append((s, x - 1, len(parent) - 1))
                else:
                    x += 1
            if y > 0:
                prev = rows[-1]
                i = j = 0
                while i < len(prev) and j < len(runs):
                    a, b = prev[i], runs[j]
                    if a[0] <= b[1] and b[0] <= a[1]:
                        ra, rb = find(a[2]), find(b[2])
                        if ra != rb:
                            parent[rb] = ra
                    if a[1] < b[1]:
                        i += 1
                    else:
                        j += 1
            rows.append(runs)
        # numbered walk areas, largest first (stable ids for one cache)
        size = {}
        for runs in rows:
            for s, e, r in runs:
                root = find(r)
                size[root] = size.get(root, 0) + e - s + 1
        order = sorted(size, key=lambda r: (-size[r], r))
        number = {r: i for i, r in enumerate(order)}
        self.rows = [[(s, e, number[find(r)]) for s, e, r in runs] for runs in rows]

    def walkable(self, x, y):
        return 0 <= x < self.w and 0 <= y < self.h and self.cells[y * self.w + x] in (0, 3)

    def comp(self, x, y):
        if not (0 <= y < self.h):
            return -1
        for s, e, c in self.rows[y]:
            if s <= x <= e:
                return c
        return -1

    def nearest(self, x, y, radius=6):
        """The walkable cell nearest (x, y) within `radius` (the cell itself first)"""
        best = None
        for r in range(radius + 1):
            for dy in range(-r, r + 1):
                for dx in range(-r, r + 1):
                    if max(abs(dx), abs(dy)) != r:
                        continue
                    if self.walkable(x + dx, y + dy):
                        d = dx * dx + dy * dy
                        if best is None or d < best[0]:
                            best = (d, x + dx, y + dy)
            if best:
                return best[1], best[2]
        return None


def grid(name):
    if name not in GRIDS:
        GRIDS[name] = Grid(name) if name in CACHE else None
    return GRIDS[name]


def known(name):
    return name in MAPS_LOADED and name in CACHE


def place(name, x, y, area=(0, 0)):
    """(x, y, comp) for a cell to walk onto: the walkable cell of a warp's touch area nearest its centre, else the
    walkable cell nearest it"""
    g = grid(name)
    if g is None:
        return None
    xs, ys = area
    best = None
    for dy in range(-ys, ys + 1):
        for dx in range(-xs, xs + 1):
            if g.walkable(x + dx, y + dy):
                d = dx * dx + dy * dy
                if best is None or d < best[0]:
                    best = (d, x + dx, y + dy)
    if best:
        cx, cy = best[1], best[2]
    else:
        c = g.nearest(x, y)
        if c is None:
            return None
        cx, cy = c
    return cx, cy, g.comp(cx, cy)


# --- the npc files

WARP = re.compile(r"^([A-Za-z0-9_@-]+),(\d+),(\d+)(?:,\d+)?\twarp2?\t[^\t]+\t(\d+),(\d+),([A-Za-z0-9_@-]+),(\d+),(\d+)")
HEADER = re.compile(r"^([A-Za-z0-9_@-]+),(\d+),(\d+)(?:,\d+)?\t(script|duplicate\(([^)]*)\))\t([^\t]+)\t([^,{\t]*)")
FLOAT = re.compile(r"^-\t(script)\t([^\t]+)\t")
FUNC = re.compile(r"^function\tscript\t")
QUEST = re.compile(r"\b(setquest|changequest|completequest|erasequest|checkquest|isbegin_quest)\b\s*\(?\s*(\d+)")
MOB = re.compile(r"^([A-Za-z0-9_@-]+),\d+,\d+(?:,\d+,\d+)?\t(?:boss_)?monster\t[^\t]+\t(\d+),(\d+)")
KAFRA_CALL = re.compile(r'callfunc\s+"F_Kafra"\s*,\s*(\d+)\s*,\s*(\d+)')

warps = {}          # (map, x, y) -> (tomap, tx, ty), the last file's wins
warp_mod = {}       # sr: (map, x, y) -> the PlayRO mod of the file that made it (None: stock)
spawn_mods = {}     # sr: (mob, map) -> the mods of the files with its lines (None: stock)


# sr: the PlayRO mod (docs/SERVER-MODS.md's id) behind a row from npc/custom/playro or nostalre-ios; None for stock
# files (and item_quests/, our copies of stock files where the stock ones stand). As tools/gen/world_atlas.py
PLAYRO_FILE_MODS = {
    "appraiser.txt": "appraiser", "buying_store.txt": "buying-clerk", "card_remover.txt": "card-remover",
    "christmas.txt": "xmas-event", "closed_fields.txt": "closed-fields", "era_keeper.txt": "era-registry",
    "old_payon.txt": "era-payon", "ruined_morocc.txt": "era-morocc", "healer.txt": "healer",
    "job_master.txt": "jobs-instant", "mercenary_recruiter.txt": "mercenary-recruiter", "mvp_room.txt": "mvp-room",
    "payon_fields.txt": "payon-fields", "restored_warps.txt": "restored-warps", "reset_master.txt": "reset-master", "satan_morroc_story.txt": "satan-morroc-story",
    "server_settings.txt": "server-settings", "warper.txt": "warper", "warp_destinations.txt": "warper",
    "wing_smith.txt": "wing-smith",
}


def file_mod(f, mp="", label=""):
    f = f.replace(os.sep, "/")
    name = os.path.basename(f)
    if "custom/nostalre-ios/" in f:
        return "nostalre-world"
    if "custom/playro/" not in f or "/item_quests/" in f:
        return None
    if name in ("era_towns.txt", "era_towns_npcs.txt"):
        twin = label.split("#")[-1] if "#" in label else ""
        if "xmas" in mp or label.startswith("Snowman"):
            return "era-xmas"
        if mp == "izlude_old" or twin.startswith("era_izl"):
            return "era-izlude"
        if mp == "alberta_old" or twin.startswith("era_alb"):
            return "era-alberta"
        return "era-registry"
    return PLAYRO_FILE_MODS.get(name, "playro")


def tag(kind, mod):
    return f"{kind}@{mod}" if mod else kind
quest_refs = {}     # unique npc key -> list of (role, quest id)
npc_place = {}      # unique npc key -> list of (map, x, y, display name)
spawns = {}         # (mob, map) -> count
kafras = []         # (map, x, y): Kafras with the teleport menu


def key_of(name):
    """An NPC's unique name: after '::', else the whole name"""
    return name.split("::")[-1].strip()


def display(name):
    return name.split("::")[0].split("#")[0].strip()


# wl: an NPC whose shown name is hidden ("???", "", "#..."): the tracker would say "Talk to ???". It gets a name to
# read: a hand-made one (NAME_OVERRIDES, by its unique name), "Marked Spot" for an invisible one (a spot you walk
# onto or click: the tracker says "Go to the marked spot"), its sprite's (SPRITE_NAMES, else the sprite constant's
# words: 4_M_SAGE_A "Sage"), its unique name's words (#morning_garbage_pile "Morning garbage pile"), else "Stranger"
# (a "???" person) or "Marked Spot"
MARKED_SPOT = "Marked Spot"
INVISIBLE = {"-1", "HIDDEN_NPC", "HIDDEN_WARP_NPC", "WARPNPC", "CLEAR_NPC", "FAKE_NPC", "111", "139", "844", "45",
             "1_SHADOW_NPC", "4_POINT_RED"}
SPRITE_NAMES = {
    "4_TREASURE_BOX": "Treasure Chest", "4_ROPEPILE": "Rope Pile", "4_CRACK": "Crack in the Wall",
    "4_ENERGY_WHITE": "Glowing Light", "4_ENERGY_BLUE": "Glowing Light", "4_ENERGY_RED": "Glowing Light",
    "4_ENERGY_YELLOW": "Glowing Light", "4_SCR_MT_ROBOTS": "Robot", "GUILD_FLAG": "Guild Flag",
    "4_EP17_BROKENBETA": "Broken Beta", "2_MONEMUS": "Monemus", "4_NASARIAN": "Nasarian", "4_M_DEATH": "Death",
    "4_SOIL": "Soil", "4_BOARD3": "Notice Board", "4_BOARD": "Notice Board", "4_BOARD2": "Notice Board",
    "2_BULLETIN_BOARD": "Notice Board", "4_BULLETIN_BOARD2": "Notice Board", "4_TRACE": "Traces",
    "4_BOX": "Box", "4_F_GHOST": "Ghost", "4_M_GHOST": "Ghost",
}
NAME_OVERRIDES = {}


def readable(name):
    return bool(re.search(r"[A-Za-z]{2}", name))


def npc_name(raw, sprite):
    # the scripts are read as latin-1: an EUC-KR mark after a name ("Cleaning Robot ¥Ø") goes
    shown = re.sub(r"\s*[^\x20-\x7e]+.*$", "", display(raw)).strip()
    if readable(shown):
        return shown
    key = key_of(raw)
    if key in NAME_OVERRIDES:
        return NAME_OVERRIDES[key]
    sp = sprite.strip()
    if sp in INVISIBLE:
        return MARKED_SPOT
    if sp in SPRITE_NAMES:
        return SPRITE_NAMES[sp]
    m = re.fullmatch(r"\d_(?:[MF]_)?([A-Z][A-Z0-9_]*)", sp)
    if m:
        words = [w for w in m.group(1).split("_") if re.fullmatch(r"[A-Z]{3,}", w) and w not in ("NPC", "EP", "DUMMY")]
        if words:
            return " ".join(w.capitalize() for w in words)
    words = [w for w in re.split(r"[_\s]+", key.lstrip("#")) if w]
    if len(words) >= 2 and all(re.fullmatch(r"[A-Za-z]{3,}", w) for w in words):
        return " ".join(words).capitalize()
    return "Stranger" if shown.startswith("?") else MARKED_SPOT


ROLE = {"setquest": "s", "changequest": "c", "completequest": "c", "erasequest": "c", "checkquest": "k",
        "isbegin_quest": "k"}

for f in FILES:
    full = os.path.join(SERVER, f)
    if not os.path.exists(full):
        continue
    cur = None
    for line in open(full, encoding="latin-1"):
        if line.lstrip().startswith("//"):
            continue
        m = WARP.match(line)
        if m:
            mp, x, y, xs, ys, tm, tx, ty = m.groups()
            warps[(mp, int(x), int(y))] = (int(xs), int(ys), tm, int(tx), int(ty))
            warp_mod[(mp, int(x), int(y))] = file_mod(f, mp)
            cur = None
            continue
        m = MOB.match(line)
        if m:
            mp, mob, n = m.group(1), int(m.group(2)), int(m.group(3))
            spawns[(mob, mp)] = spawns.get((mob, mp), 0) + max(n, 1)
            spawn_mods.setdefault((mob, mp), set()).add(file_mod(f, mp))
            continue
        m = HEADER.match(line)
        if m:
            mp, x, y, kind, src, name, sprite = m.groups()
            k = key_of(name)
            npc_place.setdefault(k, []).append((mp, int(x), int(y), npc_name(name, sprite), file_mod(f, mp, name)))
            if src:  # a duplicate: it says what its source says
                s = key_of(src)
                npc_place.setdefault(s, [])
                quest_refs.setdefault(k, [])
                quest_refs[k].append(("dup", s))
                cur = None
            else:
                cur = (k, mp, int(x), int(y))
            continue
        m = FLOAT.match(line)
        if m:
            cur = (key_of(m.group(2)), None, 0, 0)
            continue
        if FUNC.match(line):
            cur = None
            continue
        if cur is None:
            continue
        for q in QUEST.finditer(line):
            quest_refs.setdefault(cur[0], []).append((ROLE[q.group(1)], int(q.group(2))))
        m = KAFRA_CALL.search(line)
        if m and cur[1] and int(m.group(2)) not in (1, 4):
            kafras.append((cur[1], cur[2], cur[3]))

# --- the Kafras' teleport lists (npc/kafras/functions_kafras.txt F_KafSet, F_KafTele)

kfile = open(os.path.join(SERVER, "npc/kafras/functions_kafras.txt"), encoding="latin-1").read()
kafra_dest = {}
for m in re.finditer(r'@wrpD\$\[\.@j\] == "([^"]+)"\)\s*\{?\s*(?://[^\n]*\n\s*)?warp\s+"([^"]+)"\s*,\s*(\d+)\s*,\s*(\d+)', kfile):
    kafra_dest[m.group(1)] = (m.group(2), int(m.group(3)), int(m.group(4)))
kafra_lists = {}
body = kfile[kfile.index("function\tscript\tF_KafSet"):]
for m in re.finditer(r'\.@map\$ == "([^"]+)"\s*\)\s*\{(.*?)\}', body, re.S):
    town, block = m.group(1), m.group(2)
    d = re.search(r'setarray @wrpD\$\[0\],([^;]+);', block)
    p = re.search(r'setarray @wrpP\[0\],([^;]+);', block)
    if not d or not p:
        continue
    names = re.findall(r'"([^"]+)"', d.group(1))
    prices = [int(v) for v in re.findall(r"\d+", p.group(1))]
    kafra_lists[town] = list(zip(names, prices))

# --- the warper (npc/custom/playro)

warpers = []
for line in open(os.path.join(SERVER, "npc/custom/playro/warper.txt"), encoding="latin-1"):
    m = re.match(r"^([A-Za-z0-9_@-]+),(\d+),(\d+),\d+\tduplicate\(Warper#prw\)", line)
    if m:
        warpers.append((m.group(1), int(m.group(2)), int(m.group(3))))
dests = []
for line in open(os.path.join(SERVER, "npc/custom/playro/warp_destinations.txt"), encoding="latin-1"):
    m = re.search(r'F_PRW_Add",\s*(\d+),\s*"([^"]*)",\s*"([^"]+)",\s*"([^"]+)",\s*(\d+),\s*(\d+)', line)
    if m:
        dests.append((int(m.group(1)), m.group(2), m.group(3), m.group(4), int(m.group(5)), int(m.group(6))))

# --- world.txt

out = ["# PlayRO mD: the map graph for the route finder. GENERATED by ios/scripts/nav-data.py (PlayRO repo) from the",
       "# packaged server; do not edit. See lib/game/src/navigation/route.rs for the format."]
used = set()
lines = []
for (mp, x, y), (xs, ys, tm, tx, ty) in sorted(warps.items()):
    if not (known(mp) and known(tm)):
        continue
    a = place(mp, x, y, (xs, ys))
    b = place(tm, tx, ty)
    if a is None or b is None:
        continue
    used.update((mp, tm))
    # rt: then the warp's own centre and span: rAthena fires it on any cell of x-xs..x+xs, y-ys..y+ys (npc.cpp
    # npc_touch_areanpc), so a route's walk keeps off every one but its own
    lines.append(f"{tag('W', warp_mod.get((mp, x, y)))} {mp} {a[0]} {a[1]} {a[2]} {tm} {b[0]} {b[1]} {b[2]} {x} {y} {xs} {ys}")
for mp, x, y in sorted(set(kafras)):
    if not known(mp) or mp not in kafra_lists:
        continue
    a = place(mp, x, y, (1, 1))
    if a is None:
        continue
    for label, zeny in kafra_lists[mp]:
        if label not in kafra_dest:
            continue
        tm, tx, ty = kafra_dest[label]
        if not known(tm):
            continue
        b = place(tm, tx, ty)
        if b is None:
            continue
        used.update((mp, tm))
        lines.append(f"K {mp} {a[0]} {a[1]} {a[2]} {tm} {b[0]} {b[1]} {b[2]} {zeny} {label}")
for mp, x, y in warpers:
    if not known(mp):
        continue
    a = place(mp, x, y, (1, 1))
    if a is None:
        continue
    used.add(mp)
    lines.append(f"R@warper {mp} {a[0]} {a[1]} {a[2]}")
# wg: the warper lists fields and dungeons by group (a group of one place as that place)
group_size = {}
for cat, group, mp, label, x, y in dests:
    if known(mp):
        group_size[(cat, group)] = group_size.get((cat, group), 0) + 1
for cat, group, mp, label, x, y in dests:
    if not known(mp):
        continue
    b = place(mp, x, y)
    if b is None:
        continue
    used.add(mp)
    path = f"{group}|{label}" if cat != 0 and group_size[(cat, group)] > 1 else label
    lines.append(f"D@warper {mp} {b[0]} {b[1]} {b[2]} {cat} {path}")
for mp in sorted(used):
    g = grid(mp)
    out.append(f"M {mp} {g.w} {g.h}")
out += lines
path = os.path.join(CLIENT, "lib", "game", "src", "navigation", "world.txt")
os.makedirs(os.path.dirname(path), exist_ok=True)
open(path, "w").write("\n".join(out) + "\n")
print(f"{path}: {len(used)} maps, {sum(1 for l in lines if l[0] == 'W')} warps, "
      f"{sum(1 for l in lines if l[0] == 'K')} Kafra teleports, {len(warpers)} warpers, {len(dests)} destinations")

# --- quest_targets.txt


def refs(k, depth=0):
    out = []
    for r in quest_refs.get(k, []):
        if r[0] == "dup":
            if depth < 3:
                out += refs(r[1], depth + 1)
        else:
            out.append(r)
    return out


qlines = ["# PlayRO mD: quest NPCs and monster spawns. GENERATED by ios/scripts/nav-data.py (PlayRO repo); do not edit.",
          "# Q id role map x y name (role s sets, c changes or completes, k checks); S mob map count",
          "# sr: Q@mod / S@mod: only with that PlayRO server mod (docs/SERVER-MODS.md)"]
seen = set()
for k, places in sorted(npc_place.items()):
    rs = refs(k)
    if not rs:
        continue
    for mp, x, y, name, mod in places:
        if not known(mp):
            continue
        for role, qid in rs:
            row = (qid, role, mp, x, y, name, mod)
            if row in seen:
                continue
            seen.add(row)
for qid, role, mp, x, y, name, mod in sorted(seen, key=lambda r: r[:6] + (r[6] or "",)):
    qlines.append(f"{tag('Q', mod)} {qid} {role} {mp} {x} {y} {name}")
nspawn = 0
for (mob, mp), n in sorted(spawns.items()):
    if known(mp):
        mods = spawn_mods.get((mob, mp), {None})
        qlines.append(f"{tag('S', next(iter(mods)) if len(mods) == 1 else None)} {mob} {mp} {n}")
        nspawn += 1
path = os.path.join(CLIENT, "lib", "game", "src", "data_table", "quest_targets.txt")
open(path, "w").write("\n".join(qlines) + "\n")
print(f"{path}: {len(seen)} quest NPC rows ({len({r[0] for r in seen})} quests), {nspawn} spawn rows")
