#!/usr/bin/env python3
"""mE: generates lib/game/data/world_atlas.txt, the modern world map's data (lib/game/src/world_atlas.rs reads it).

Inputs (read only):
  --grf      the game's data.grf (map sizes from data/<map>.gat, which maps have a minimap, data/mappostable.txt)
  --server   the rAthena tree (npc/re/scripts_main.conf and what it imports: warps, monsters, Kafras, NPCs)
  --extra    PlayRO's server additions (ios/server-data: scripts_custom.append.txt, map_conf.append.txt and their
             npc/custom files), read after the server's own, as package.sh appends them
Output: the atlas text (see the header the script writes) on stdout.

Placement: every outdoor map joined to another by an edge portal (a warp near one map's border landing near the
other's) is a node; each portal says "this cell of A is that cell of B", and the kRO world map's rect (mappostable)
is a weak pull toward the painted map's layout. A least-squares relaxation solves the offsets. Hand fixes: FIXES below.
wl: the lands with no kRO rect (Amatsu, Kunlun, the New World...: LANDS below) are stitched each on its own and laid
out as islands in the sea around the painted continent (L lines; their maps are M lines like the continent's).
Usage: world_atlas.py --grf data.grf --server upstream/server --extra ios/server-data > lib/game/data/world_atlas.txt
"""
import argparse
import os
import re
import struct
import sys
import zlib
from collections import defaultdict, deque


class Grf:
    def __init__(self, path):
        self.f = open(path, "rb")
        h = self.f.read(46)
        version = struct.unpack_from("<I", h, 42)[0]
        count = struct.unpack_from("<I", h, 38)[0]
        if version == 0x300:
            off, wide = struct.unpack_from("<Q", h, 30)[0], True
        else:
            off, wide = struct.unpack_from("<I", h, 30)[0], False
            count = count - struct.unpack_from("<I", h, 34)[0] - 7
        self.f.seek(46 + off)
        if wide:
            self.f.read(4)
        comp, _ = struct.unpack("<II", self.f.read(8))
        t = zlib.decompress(self.f.read(comp))
        self.e, p = {}, 0
        for _ in range(count):
            end = t.index(b"\0", p)
            name = t[p:end].decode("cp949", "replace").replace("\\", "/").lower()
            p = end + 1
            cs, ca, rs, fl = struct.unpack_from("<IIIB", t, p)
            p += 13
            o = struct.unpack_from("<Q" if wide else "<I", t, p)[0]
            p += 8 if wide else 4
            self.e[name] = (cs, ca, rs, fl, o)

    def has(self, n):
        return n.lower() in self.e

    def read(self, n):
        cs, ca, rs, fl, o = self.e[n.lower()]
        self.f.seek(46 + o)
        return zlib.decompress(self.f.read(ca))

    def read_head(self, n, size):
        return self.read(n)[:size]


MINIMAP = "data/texture/유저인터페이스/map/{}.bmp"

# era alternates and copies: drawn at (and searched as) their base map's place
ALIASES = {
    "payo2": "payon", "pa2_in01": "payon_in01", "morocc_fut": "morocc", "izlude_old": "izlude",
    "alberta_old": "alberta", "prt_xmas": "prontera", "prt_chxmas": "prt_church", "gef_xmas": "geffen",
    "alb_xmas": "alberta", "alde_xmas": "aldebaran", "izlude_a": "izlude", "izlude_b": "izlude",
    "izlude_c": "izlude", "izlude_d": "izlude", "prt_fild08a": "prt_fild08", "prt_fild08b": "prt_fild08",
    "prt_fild08c": "prt_fild08", "prt_fild08d": "prt_fild08", "moc_fild20": "moc_fild12",
    "moc_fild21": "moc_fild12", "moc_fild22": "moc_fild12", "moc_fild22b": "moc_fild12",
}

# towns (a town marker and label; the search's "Towns")
TOWNS = """prontera izlude geffen payon morocc alberta aldebaran comodo umbala niflheim yuno einbroch einbech lighthalzen
hugel rachel veins juno amatsu gonryun louyang ayothaya moscovia brasilis dewata malangdo malaya mora eclage
dicastes01 lasagna manuk splendide mid_camp xmas jawaii nameless_n moc_ruins ra_temple rockridge""".split()

# region labels (shown zoomed out): the name and the maps whose middle it sits on
REGIONS = [
    ("Rune-Midgarts Kingdom", ["prontera", "prt_fild08", "prt_fild05"]),
    ("Sograt Desert", ["moc_fild12", "moc_fild17", "moc_fild18"]),
    ("Payon Forest", ["pay_fild01", "pay_fild07", "payon"]),
    ("Geffen", ["geffen", "gef_fild07", "gef_fild10"]),
    ("Mjolnir Mountains", ["mjolnir_04", "mjolnir_05", "mjolnir_08"]),
    ("Schwarzwald Republic", ["yuno", "yuno_fild03", "hu_fild05"]),
    ("Einbroch Region", ["ein_fild05", "einbroch", "ein_fild07"]),
    ("Arunafeltz", ["rachel", "ra_fild05", "ra_fild08"]),
    ("Veins Canyon", ["veins", "ve_fild03", "ve_fild06"]),
    ("Comodo Coast", ["comodo", "cmd_fild02", "cmd_fild07"]),
    ("Umbala Jungle", ["umbala", "um_fild02"]),
    ("Lighthalzen", ["lighthalzen", "lhz_fild02"]),
]

# placements the solve gets wrong (map: (dx, dy) world cells added after the solve)
FIXES = {}

# wl: the lands off the continent (no kRO rect, joined to it by ship, airship or warper only), each stitched on its
# own from its warps and drawn as an island in the sea around the continent (Elden Ring style).
# (seed map, label, side of the continent, art) in the order each side lays them out; the land is every outdoor map
# its warps reach that is not on the continent. side: N (above, west to east), E (right, north to south), S (below,
# west to east), W (left, north to south). art: (n, quadrant) of data/texture/유저인터페이스/worldmap_localizing<n>.bmp
# (kRO's painted inset of that land: four 640x512 panels), drawn far out as the continent's painted map is
LANDS = [
    ("mid_camp", "New World", "N", None),
    ("dicastes01", "El Dicastes", "N", None),
    ("mora", "Bifrost", "N", None),
    ("xmas", "Lutie", "N", None),
    ("moscovia", "Moscovia", "N", (2, 0)),
    ("amatsu", "Amatsu", "E", (1, 0)),
    ("gonryun", "Kunlun", "E", (1, 1)),
    ("louyang", "Louyang", "E", (1, 2)),
    ("ayothaya", "Ayothaya", "E", (1, 3)),
    ("jawaii", "Jawaii", "E", None),
    ("dewata", "Dewata", "S", (2, 2)),
    ("malaya", "Port Malaya", "S", (2, 3)),
    ("malangdo", "Malangdo", "S", None),
    ("lasagna", "Lasagna", "S", None),
    ("brasilis", "Brasilis", "W", (2, 1)),
    ("rockrdg1", "Rockridge", "W", None),
    ("niflheim", "Niflheim", "W", None),
]
# maps a land's warps reach that stay off it (interiors and scenes under an outdoor-looking name)
LAND_SKIP = {"ma_scene01", "mid_campin", "dali", "dali02", "yggdrasil01"}
LAND_GAP = 360     # world cells of sea between the continent's painted map, the lands and each other
LAND_MARGIN = 140  # a land's frame around its maps
ART_ASPECT = 640 / 512

EDGE = 28
# wm: a town's gates (TOWN_GATE cells of its border and the field's) line it up with the fields beyond (see main)
TOWN_GATE = 60
TOWN_SLIDE_MIN = 20

# hg: an outdoor map left off the atlas (no kRO rect, and its warps sit further in from the border than EDGE: the
# fields Renewal closed, which PlayRO opens again) is stitched to the atlas maps beside it after the solve. A warp
# within STITCH_EDGE of both borders (on facing sides) joins them, its ends taken in to STITCH_INSET from the border
# (where an edge portal's ends sit), so the field abuts its neighbours as the continent's own fields do
STITCH_EDGE = 90
STITCH_INSET = 20

DUNGEON = re.compile(r"dun|anthell|maze|sewb|gefenia|abyss|thor_v|tha_t|juperos|jupe_|ra_san|moc_pryd|in_sphinx|"
                     r"treasure|alb2trea|c_tower|odin_tem|abbey|nyd_|ecl_tdun|1@|2@|gl_cas|gl_ch|gl_church|gl_knt|"
                     r"gl_prison|gl_sew|gl_step|gl_dun|glast_01|lhz_dun|kh_dun|mag_dun|ice_dun|xmas_dun|nif_fild|"
                     r"niflheim|bra_dun|dic_dun|lasa_dun|dew_dun|mal_dun|man_|spl_|bif_|tur_dun|iz_dun|beach_dun")
INTERIOR = re.compile(r"_in\d*$|_in_|in\d\d$|_pre$|_cas\d|cas\d\d|_gld|church|_que|que_|job_|_lib|prison|_arena|"
                      r"_are\d|_are_|_room|_hall|_tower|_pri|_rest|_house|airport|airplane|_air\d|_ship|_bat|guild|"
                      r"_q$|_st$|^pvp|^gvg|arena|_fild08[a-d]$|clock|_temple$|ra_temple|_inn|_pub|pub_|_bar$")


def kind_of(mp, town):
    if mp in town:
        return "T"
    if DUNGEON.search(mp):
        return "D"
    if INTERIOR.search(mp):
        return "I"
    if "fild" in mp or mp.startswith("mjolnir") or mp.startswith("gef_fild") or mp in ("pay_arche", "moc_ruins"):
        return "F"
    return "O"  # cells from a border that make a warp an edge portal


def resolve_scripts(server, extra):
    files, seen = [], set()

    def conf(path, root):
        try:
            text = open(path, encoding="latin-1").read()
        except OSError:
            return
        for line in text.splitlines():
            line = line.split("//")[0].strip()
            m = re.match(r"(npc|import):\s*(\S+)", line)
            if not m:
                continue
            kind, rel = m.groups()
            cand = [os.path.join(extra, rel), os.path.join(server, rel)] if rel.startswith("npc/custom/") else [os.path.join(server, rel)]
            p = next((c for c in cand if os.path.exists(c)), None)
            if not p:
                continue
            if kind == "import":
                conf(p, root)
            elif p not in seen:
                seen.add(p)
                files.append(p)

    conf(os.path.join(server, "npc/re/scripts_main.conf"), server)
    conf(os.path.join(extra, "map_conf.append.txt"), server)
    conf(os.path.join(extra, "scripts_custom.append.txt"), server)
    return files


HEAD = re.compile(r"^([A-Za-z0-9_@.\-]+),(\d+),(\d+)(?:,(\d+))?(?:,(\d+))?\t+(warp2?|script|shop|cashshop|itemshop|pointshop|trader|marketshop|duplicate\([^)]*\)|monster|boss_monster)\t+([^\t]+)\t*(.*)$")


# wm: a script NPC's own warp command (Thanatos Tower's door, the Culvert's guard...), for the ways in only
SCRIPT_WARP = re.compile(r'\bwarp\s*\(?\s*"([A-Za-z0-9_@]+)"\s*,\s*(\d+)\s*,\s*(\d+)')


def parse_scripts(files):
    """(warps, mobs, npcs); NPC_WARPS gets the script NPCs' warp commands as (map, x, y, dest, dx, dy)"""
    warps, mobs, npcs, scripts = [], [], [], {}
    for path in files:
        try:
            lines = open(path, encoding="latin-1").read().splitlines()
        except OSError:
            continue
        here = None  # wm: the script NPC whose body this is (its map and cell)
        for line in lines:
            if here and "warp" in line and not line.lstrip().startswith("//"):
                for wm in SCRIPT_WARP.finditer(line):
                    NPC_WARPS.append((here[0], here[1], here[2], wm.group(1).lower(), int(wm.group(2)), int(wm.group(3))))
            if line.startswith("//") or "\t" not in line:
                continue
            m = HEAD.match(line.rstrip())
            if not m:
                continue
            mp, x, y, a4, a5, kind, name, rest = m.groups()
            mp, x, y = mp.lower(), int(x), int(y)
            here = (mp, x, y) if kind.startswith("script") and mp != "-" else None
            if kind.startswith("warp"):
                # wx: a warp line with a comment after it (prt_maze01's "/*To No.1-21*/", 1@mist's "//Rem") is
                # still a warp
                f = re.sub(r"/\*.*?\*/", "", rest).split("//")[0].split(",")
                if len(f) >= 5:
                    try:
                        warps.append((mp, x, y, f[2].strip().lower(), int(f[3]), int(f[4])))
                        WARP_MODS[(mp, x, y, f[2].strip().lower())] = npc_mod(path, mp)
                    except ValueError:
                        pass
            elif kind in ("monster", "boss_monster"):
                f = rest.split(",")
                try:
                    mobs.append((mp, name.strip(), int(f[0]), int(f[1]) if len(f) > 1 else 1, kind == "boss_monster"))
                    MOB_MODS.setdefault((mp, int(f[0])), set()).add(npc_mod(path, mp))
                except ValueError:
                    pass
            else:
                sprite = rest.split(",")[0].strip().rstrip("{").strip()
                if kind.startswith("duplicate"):
                    sprite = rest.split(",")[0].strip()
                label = name.split("::")[0]
                if sprite in ("-1", "FAKE_NPC", "HIDDEN_NPC", "HIDDEN_WARP_NPC", "WARPNPC", "45", "139", "111", "844", "") or mp == "-":
                    continue
                npcs.append((mp, x, y, label.strip(), sprite, npc_mod(path, mp, name)))
    return warps, mobs, npcs


# sr: the PlayRO mod (docs/SERVER-MODS.md's id, PlayRO repo) behind an NPC of npc/custom/playro or nostalre-ios: the
# client hides its pin on a server whose capability handshake lacks it. Stock files' NPCs (and item_quests/, our
# copies of stock files at the stock places) carry none
PLAYRO_NPC_MODS = {
    "appraiser.txt": "appraiser", "buying_store.txt": "buying-clerk", "card_remover.txt": "card-remover",
    "christmas.txt": "xmas-event", "closed_fields.txt": "closed-fields", "era_keeper.txt": "era-registry",
    "old_payon.txt": "era-payon", "ruined_morocc.txt": "era-morocc", "healer.txt": "healer",
    "job_master.txt": "jobs-instant", "mercenary_recruiter.txt": "mercenary-recruiter", "mvp_room.txt": "mvp-room",
    "payon_fields.txt": "payon-fields", "restored_warps.txt": "restored-warps", "reset_master.txt": "reset-master", "satan_morroc_story.txt": "satan-morroc-story",
    "server_settings.txt": "server-settings", "warper.txt": "warper", "wing_smith.txt": "wing-smith",
}
# sr: the mods of the warps and spawns parse_scripts read ((map, x, y, dest) -> mod; (map, mob) -> mods), and of
# the era alternates (A lines)
WARP_MODS = {}
MOB_MODS = {}
NPC_WARPS = []
ALIAS_MODS = {"payo2": "era-payon", "pa2_in01": "era-payon", "morocc_fut": "era-morocc", "izlude_old": "era-izlude",
              "alberta_old": "era-alberta", "prt_xmas": "era-xmas", "prt_chxmas": "era-xmas", "gef_xmas": "era-xmas",
              "alb_xmas": "era-xmas", "alde_xmas": "era-xmas"}


def tagged(kind, mod):
    return f"{kind}@{mod}" if mod else kind


# era_towns.txt / era_towns_npcs.txt: by the era map they stand on, or today's twin's name (on the base town)
ERA_MAP_MODS = {"izlude_old": "era-izlude", "alberta_old": "era-alberta", "era_izl": "era-izlude", "era_alb": "era-alberta"}


def npc_mod(path, mp, label=""):
    p = path.replace(os.sep, "/")
    name = os.path.basename(p)
    if "/npc/custom/nostalre-ios/" in p:
        return "nostalre-world"
    if "/npc/custom/playro/" not in p or "/item_quests/" in p:
        return None
    if name in ("era_towns.txt", "era_towns_npcs.txt", "era_keeper.txt"):
        twin = label.split("#")[-1] if "#" in label else ""
        if "xmas" in mp or label.startswith("Snowman"):
            return "era-xmas"
        for key, mod in ERA_MAP_MODS.items():
            if mp == key or twin.startswith(key):
                return mod
        return "era-registry"
    return PLAYRO_NPC_MODS.get(name, "playro")


def mob_names(server):
    names = {}
    for f in ("db/re/mob_db.yml", "db/import/mob_db.yml"):
        try:
            text = open(os.path.join(server, f), encoding="utf-8", errors="replace").read()
        except OSError:
            continue
        mid = None
        for line in text.splitlines():
            m = re.match(r"\s+- Id:\s*(\d+)", line)
            if m:
                mid = int(m.group(1))
                continue
            m = re.match(r"\s+Name:\s*(.+)", line)
            if m and mid is not None and mid not in names:
                names[mid] = m.group(1).strip().strip('"')
    return names


def clean_npc_name(label):
    label = label.split("#")[0].strip()
    if not label or label.startswith("_") or label.startswith("$") or re.fullmatch(r"[\W\d_]+", label):
        return None
    return label


def stitch_off_atlas(warps, size, indoor, pos, town):
    """hg: places the outdoor maps the solve left off (see STITCH_EDGE) next to the placed maps they have warps to,
    repeatedly (a field beyond a stitched field follows), each at the mean of what its joins say. A place that would
    cover a placed map is left off (reported on stderr). Returns the maps placed (pos is updated)"""
    opposite = {"w": "e", "e": "w", "s": "n", "n": "s"}

    def end(mp, x, y):
        w, h = size(mp)
        d = {"w": x, "e": w - 1 - x, "s": y, "n": h - 1 - y}
        side = min(d, key=d.get)
        if d[side] > STITCH_EDGE:
            return None
        inset = min(d[side], STITCH_INSET)
        if side == "w":
            x = inset
        elif side == "e":
            x = w - 1 - inset
        elif side == "s":
            y = inset
        else:
            y = h - 1 - inset
        return x, y, side

    def cand(mp):
        return (mp not in pos and mp not in ALIASES and size(mp) and not indoor.search(mp)
                and kind_of(mp, town) in ("F", "T"))

    joins = defaultdict(list)
    for (s, x, y, d, dx, dy) in warps:
        if s == d or not size(s) or not size(d):
            continue
        a, b = end(s, x, y), end(d, dx, dy)
        if not a or not b or opposite[a[2]] != b[2]:
            continue
        for (m, (mx, my, _), n, (nx, ny, _)) in ((s, a, d, b), (d, b, s, a)):
            if cand(m):
                joins[m].append((n, mx, my, nx, ny))
    added, rejected = [], set()
    changed = True
    while changed:
        changed = False
        for m in sorted(joins):
            if m in pos or m in rejected:
                continue
            got = []
            for (n, mx, my, nx, ny) in joins[m]:
                if n not in pos:
                    continue
                hm, hn = size(m)[1], size(n)[1]
                # P_m + (mx, hm - my) == P_n + (nx, hn - ny)
                got.append((pos[n][0] + nx - mx, pos[n][1] + (hn - ny) - (hm - my)))
            if not got:
                continue
            px, py = sum(g[0] for g in got) / len(got), sum(g[1] for g in got) / len(got)
            w, h = size(m)
            worst = 0.0
            for n, (qx, qy) in pos.items():
                nw, nh = size(n)
                ox = min(px + w, qx + nw) - max(px, qx)
                oy = min(py + h, qy + nh) - max(py, qy)
                if ox > 0 and oy > 0:
                    worst = max(worst, ox * oy / min(w * h, nw * nh))
            if worst > 0.3:
                print(f"stitch: {m} left off (would cover {worst:.0%} of a placed map)", file=sys.stderr)
                rejected.add(m)
                continue
            pos[m] = [px, py]
            added.append(m)
            changed = True
    return added


def place_lands(warps, size, indoor, continent, near_edge, painted):
    """wl: each land in LANDS stitched on its own (a warp near both maps' borders joins those cells, as on the
    continent; any other warp between two of its outdoor maps puts the far map against the side of the near one the
    warp is on) and laid out around the continent's painted map. Returns ([(label, x, y, w, h, art, seed)], {map: [X, Y]})"""
    adj = defaultdict(list)
    for (s, x, y, d, dx, dy) in warps:
        if s == d or s in ALIASES or d in ALIASES or indoor.search(s) or indoor.search(d):
            continue
        if not size(s) or not size(d) or s in continent or d in continent or s in LAND_SKIP or d in LAND_SKIP:
            continue
        adj[s].append((d, x, y, dx, dy))
        adj[d].append((s, dx, dy, x, y))
    taken = set()
    solved = []
    for seed, label, side, art in LANDS:
        if not size(seed) or seed in continent or seed in taken:
            continue
        land, q = [seed], deque([seed])
        taken.add(seed)
        while q:
            u = q.popleft()
            for (v, *_) in sorted(adj[u]):
                if v not in taken:
                    taken.add(v)
                    land.append(v)
                    q.append(v)
        # one joint per pair of maps: every warp between them on the edges, else the one nearest its map's side
        best = {}
        for s in land:
            ws, hs = size(s)
            for (d, x, y, dx, dy) in adj[s]:
                wd, hd = size(d)
                ox, oy = dx - x, (hd - dy) - (hs - y)  # P_s = P_d + (ox, oy)
                key = tuple(sorted((s, d)))
                if near_edge(s, x, y) and near_edge(d, dx, dy):
                    best.setdefault(key, [-1, []])
                    if best[key][0] != -1:
                        best[key] = [-1, []]
                    best[key][1].append((s, d, ox, oy))
                    continue
                gap, edge = min((x, "W"), (ws - x, "E"), (y, "S"), (hs - y, "N"))
                if edge == "W":
                    ox = wd
                elif edge == "E":
                    ox = -ws
                elif edge == "S":
                    oy = -hs
                else:
                    oy = hd
                if key not in best or (best[key][0] != -1 and gap < best[key][0]):
                    best[key] = [gap, [(s, d, ox, oy)]]
        cons = defaultdict(list)
        for _, joints in sorted(best.values(), key=lambda b: str(b)):
            for (s, d, ox, oy) in joints:
                cons[s].append((d, ox, oy))
                cons[d].append((s, -ox, -oy))
        lp = {n: [0.0, 0.0] for n in land}

        def separate():
            # maps that overlap (more than a border's width) are pushed apart along the shorter overlap
            for i, a in enumerate(land):
                for b in land[i + 1:]:
                    (wa, ha), (wb, hb) = size(a), size(b)
                    ovx = min(lp[a][0] + wa, lp[b][0] + wb) - max(lp[a][0], lp[b][0])
                    ovy = min(lp[a][1] + ha, lp[b][1] + hb) - max(lp[a][1], lp[b][1])
                    if ovx <= 16 or ovy <= 16:
                        continue
                    axis = 0 if ovx < ovy else 1
                    push = (ovx if axis == 0 else ovy) / 2 + 1
                    sign = 1 if lp[b][axis] + (wb, hb)[axis] / 2 >= lp[a][axis] + (wa, ha)[axis] / 2 else -1
                    lp[a][axis] -= push * sign
                    lp[b][axis] += push * sign

        for it in range(1500):
            for n in land[1:]:
                if cons[n]:
                    lp[n] = [sum(lp[v][0] + ox for v, ox, _ in cons[n]) / len(cons[n]),
                             sum(lp[v][1] + oy for v, _, oy in cons[n]) / len(cons[n])]
            if it >= 500:
                separate()
        for _ in range(200):
            separate()
        x0 = min(lp[n][0] for n in land)
        y0 = min(lp[n][1] for n in land)
        x1 = max(lp[n][0] + size(n)[0] for n in land)
        y1 = max(lp[n][1] + size(n)[1] for n in land)
        fw, fh = x1 - x0 + 2 * LAND_MARGIN, y1 - y0 + 2 * LAND_MARGIN
        if art:
            if fw / fh < ART_ASPECT:
                fw = fh * ART_ASPECT
            else:
                fh = fw / ART_ASPECT
        # the maps' offsets inside the frame (centred)
        cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
        inner = {n: (lp[n][0] - cx + fw / 2, lp[n][1] - cy + fh / 2) for n in land}
        solved.append((label, side, fw, fh, f"{art[0]}:{art[1]}" if art else "-", seed, inner))
    # the continent's painted map in world cells: the lands sit in the sea around it
    kx, ox, ky, oy = painted
    px0, py0 = -ox / kx, -oy / ky
    px1, py1 = px0 + 1280 / kx, py0 + 1024 / ky
    lands, pos = [], {}
    cursor = {"N": px0, "E": py0, "S": px0, "W": py0}
    for label, side, fw, fh, art, seed, inner in solved:
        if side == "N":
            x, y = cursor["N"], py0 - LAND_GAP - fh
            cursor["N"] += fw + LAND_GAP
        elif side == "S":
            x, y = cursor["S"], py1 + LAND_GAP
            cursor["S"] += fw + LAND_GAP
        elif side == "E":
            x, y = px1 + LAND_GAP, cursor["E"]
            cursor["E"] += fh + LAND_GAP
        else:
            x, y = px0 - LAND_GAP - fw, cursor["W"]
            cursor["W"] += fh + LAND_GAP
        lands.append((label, x, y, fw, fh, art, seed))
        for n, (ix, iy) in inner.items():
            pos[n] = [x + ix, y + iy]
    return lands, pos


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--grf", required=True)
    ap.add_argument("--server", required=True)
    ap.add_argument("--extra", required=True)
    a = ap.parse_args()

    grf = Grf(a.grf)
    sizes = {}

    def size(mp):
        if mp not in sizes:
            n = f"data/{mp}.gat"
            if grf.has(n):
                d = grf.read(n)
                sizes[mp] = struct.unpack_from("<ii", d, 6)
            else:
                sizes[mp] = None
        return sizes[mp]

    rects = {}
    for line in grf.read("data/mappostable.txt").decode("latin-1").splitlines():
        f = line.split("#")
        if len(f) >= 6 and f[0].strip().isdigit():
            try:
                rects[f[1].replace(".rsw", "").lower()] = tuple(int(v) for v in f[2:6])
            except ValueError:
                pass

    files = resolve_scripts(a.server, a.extra)
    warps, mobs, npcs = parse_scripts(files)
    names = mob_names(a.server)

    def near_edge(mp, x, y):
        s = size(mp)
        if not s:
            return False
        w, h = s
        return x < EDGE or y < EDGE or x >= w - EDGE or y >= h - EDGE

    indoor = re.compile(r"(_in\d*$|_in_|dun\d|_dun|_tower|gld|_cas|maze|_sea$|_tem\d|sphinx|pryd|anthell|orcsdun|treasure|_temple$|alb2trea|tur_dun|izlu2dun|jupe|abbey|thor|kh_|odin|ice_dun|que_|job_|tha_|nif_in|um_dun|gon_dun|lou_dun|ama_dun|ayo_dun|ein_dun|lhz_dun|mag_dun|mosk_dun|pay_dun|prt_sewb|iz_dun|beach_dun|xmas_dun|c_tower|ra_san|bra_dun|dic_dun|ecl_tdun|mal_dun|lasa_dun|dew_dun|1@|2@|@)")
    # edge portals between outdoor maps
    pairs = []
    for (s, x, y, d, dx, dy) in warps:
        if s == d or s in ALIASES or d in ALIASES:
            continue
        if indoor.search(s) or indoor.search(d):
            continue
        if near_edge(s, x, y) and near_edge(d, dx, dy):
            pairs.append((s, x, y, d, dx, dy))
    graph = defaultdict(set)
    for s, _, _, d, _, _ in pairs:
        graph[s].add(d)
        graph[d].add(s)
    # components that hold a kRO rect
    nodes = set(graph) | set(rects)
    comp, cid = {}, 0
    for n in sorted(nodes):
        if n in comp:
            continue
        q = deque([n])
        comp[n] = cid
        while q:
            u = q.popleft()
            for v in graph[u]:
                if v not in comp:
                    comp[v] = cid
                    q.append(v)
        cid += 1
    keep_comp = {comp[n] for n in rects if size(n)}
    placed = sorted(n for n in nodes if comp[n] in keep_comp and size(n))

    # kRO px -> world cells: a field rect is ~58 px across for ~ a 380 cell field
    K = 6.6
    pos = {}
    for n in placed:
        w, h = size(n)
        if n in rects:
            l, t, r, b = rects[n]
            cx, cy = (l + r) / 2 * K, (t + b) / 2 * K
            pos[n] = [cx - w / 2, cy - h / 2]
    # unrected maps start at a neighbour's place
    for _ in range(50):
        for n in placed:
            if n in pos:
                continue
            for v in graph[n]:
                if v in pos:
                    pos[n] = list(pos[v])
                    break
    placed = [n for n in placed if n in pos]
    # constraints: world(A, a) == world(B, b); world(m, (cx, cy)) = (X + cx, Y + h - cy)
    cons = defaultdict(list)
    for s, x, y, d, dx, dy in pairs:
        if s not in pos or d not in pos:
            continue
        hs, hd = size(s)[1], size(d)[1]
        # P_s + (x, hs - y) == P_d + (dx, hd - dy)
        ox, oy = dx - x, (hd - dy) - (hs - y)
        cons[s].append((d, ox, oy))
        cons[d].append((s, -ox, -oy))
    # wm: the kRO rect's pull (per portal). 0.01 let the portals drag boxes up to 40% of a map off their painted slot
    # (Payon Forest 6, Alberta), so the lit minimap stepped off the painted land in the fog beside it; 0.1 keeps every
    # box within 30% of its slot (worldmap-align-check.py PAINT) for portal ends ~7 cells further apart on average
    prior_w = float(os.environ.get("ATLAS_PRIOR", "0.1"))
    prior = {}
    for n in placed:
        if n in rects:
            l, t, r, b = rects[n]
            w, h = size(n)
            prior[n] = ((l + r) / 2 * K - w / 2, (t + b) / 2 * K - h / 2)
    for _ in range(4000):
        for n in placed:
            sx = sy = wt = 0.0
            for (v, ox, oy) in cons[n]:
                sx += pos[v][0] + ox
                sy += pos[v][1] + oy
                wt += 1
            if n in prior:
                sx += prior[n][0] * prior_w * max(1, len(cons[n]))
                sy += prior[n][1] * prior_w * max(1, len(cons[n]))
                wt += prior_w * max(1, len(cons[n]))
            if wt:
                pos[n] = [sx / wt, sy / wt]
    res = sorted(((abs(pos[n][0] - pos[v][0] - ox) + abs(pos[n][1] - pos[v][1] - oy)), n, v) for n in placed for (v, ox, oy) in cons[n])
    if os.environ.get("ATLAS_DEBUG"):
        for r in res[-25:]:
            print("residual %.0f %s %s" % r, file=sys.stderr)
    print("portal residual mean %.1f max %.0f" % (sum(r[0] for r in res) / max(1, len(res)), res[-1][0] if res else 0), file=sys.stderr)
    # wm: a town's exits are often further in than EDGE (Rachel's at 25 and 275 of 300), so the solve leaves it
    # where kRO paints it and its gates can sit a third of a field out of line with the roads beyond them. Each town
    # is slid across its gates (not along them: the gap around a town is its painted slot's) by the mean of what its
    # gates to fields say, when they all agree on the direction
    town_set = set(TOWNS)
    for n in sorted(town_set & set(placed)):
        wn, hn = size(n)
        gates = []
        for (s_, x, y, d, dx, dy) in warps:
            if s_ != n or d not in pos or d == n or d in town_set or indoor.search(d):
                continue
            wd, hd = size(d)
            side = min((x, "W"), (wn - 1 - x, "E"), (y, "S"), (hn - 1 - y, "N"))
            dside = min((dx, "W"), (wd - 1 - dx, "E"), (dy, "S"), (hd - 1 - dy, "N"))
            if side[0] <= TOWN_GATE and dside[0] <= TOWN_GATE and {side[1], dside[1]} in ({"W", "E"}, {"N", "S"}):
                gates.append((side[1], x, y, d, dx, dy))

        def badness(px, py):
            # across a gate: its two ends out of line; along it: the boxes further apart than the slot allows
            bad = 0.0
            for (sd, x, y, d, dx, dy) in gates:
                wd, hd = size(d)
                ax, ay = px + x, py + hn - y
                bx, by = pos[d][0] + dx, pos[d][1] + hd - dy
                across = abs(ay - by) if sd in "WE" else abs(ax - bx)
                if sd == "E":
                    along = pos[d][0] - (px + wn)
                elif sd == "W":
                    along = px - (pos[d][0] + wd)
                elif sd == "S":
                    along = pos[d][1] - (py + hn)
                else:
                    along = py - (pos[d][1] + hd)
                bad += max(0.0, across - 20) + max(0.0, along - 120) + max(0.0, -along - 80)
            return bad

        for axis in (0, 1):
            v = []
            for (sd, x, y, d, dx, dy) in gates:
                wd, hd = size(d)
                if axis == 1 and sd in "WE":
                    v.append((pos[d][1] + hd - dy) - (pos[n][1] + hn - y))
                elif axis == 0 and sd in "NS":
                    v.append((pos[d][0] + dx) - (pos[n][0] + x))
            if not v or not (all(t > 0 for t in v) or all(t < 0 for t in v)):
                continue
            mean = sum(v) / len(v)
            moved = list(pos[n])
            moved[axis] += mean
            if abs(mean) > TOWN_SLIDE_MIN and badness(*moved) < badness(*pos[n]) - TOWN_SLIDE_MIN:
                print(f"town {n}: slid {mean:+.0f} cells in {'y' if axis else 'x'} by {len(v)} of its {len(gates)} gates",
                      file=sys.stderr)
                pos[n] = moved
    for n, (fx, fy) in FIXES.items():
        if n in pos:
            pos[n][0] += fx
            pos[n][1] += fy
    # painted map fit: kRO px = k * world-centre + o (x and y apart), over the rected maps
    def fit(axis):
        xs, ys = [], []
        for n in placed:
            if n in rects:
                w, h = size(n)
                c = pos[n][axis] + (w if axis == 0 else h) / 2
                l, t, r, b = rects[n]
                xs.append(c)
                ys.append((l + r) / 2 if axis == 0 else (t + b) / 2)
        mx, my = sum(xs) / len(xs), sum(ys) / len(ys)
        k = sum((x - mx) * (y - my) for x, y in zip(xs, ys)) / sum((x - mx) ** 2 for x in xs)
        return k, my - k * mx
    kx, ox = fit(0)
    ky, oy = fit(1)
    # normalise so the world starts near 0,0
    minx = min(pos[n][0] for n in placed)
    miny = min(pos[n][1] for n in placed)
    for n in placed:
        pos[n][0] -= minx
        pos[n][1] -= miny
    ox += kx * minx
    oy += ky * miny

    lands, land_pos = place_lands(warps, size, indoor, set(placed), near_edge, (kx, ox, ky, oy))
    for n, p in land_pos.items():
        pos[n] = p
    stitched = stitch_off_atlas(warps, size, indoor, pos, set(TOWNS))
    continent = list(placed) + stitched
    placed = placed + stitched + sorted(land_pos)

    # entrances: for every other map, the atlas cell its shortest warp chain starts from
    out_warps = defaultdict(list)
    for s, x, y, d, dx, dy in warps:
        out_warps[s].append((x, y, d, dx, dy))
    placed_set = set(placed)
    entrance = {}
    q = deque()
    for n in placed:
        for (x, y, d, dx, dy) in out_warps[n]:
            if d not in placed_set and d not in entrance:
                entrance[d] = (n, x, y)
                q.append(d)
    while q:
        u = q.popleft()
        for (x, y, d, dx, dy) in out_warps[u]:
            if d not in placed_set and d not in entrance:
                entrance[d] = entrance[u]
                q.append(d)
    # wm: a map no warp line leads into is placed by its way out (a warp from it to an atlas map comes out at the
    # door: that cell is its way in), then by a script NPC's warp command (Thanatos Tower's door, the Culvert's
    # guard: an NPC on an atlas map or on a map already placed); the floors past it follow by their warps in. Only
    # dungeons and outdoor maps (an event room or a quest scene stays off the map and out of the search); an era copy
    # (ALIASES) is drawn at its base map and needs none
    town_kinds = set(TOWNS)

    def wanted(m):
        return m not in ALIASES and size(m) is not None and kind_of(m, town_kinds) in ("D", "F", "T")
    npc_out = defaultdict(list)
    for (s, x, y, d, dx, dy) in NPC_WARPS:
        if s != d:
            npc_out[s].append((x, y, d, dx, dy))

    extra = set()  # the ways in found here; a room passed through on the way to a floor is dropped after

    def spread():
        while q:
            u = q.popleft()
            for (x, y, d, dx, dy) in out_warps[u] + npc_out[u]:
                if d not in placed_set and d not in entrance and d not in ALIASES:
                    entrance[d] = entrance[u]
                    extra.add(d)
                    q.append(d)

    changed = True
    while changed:
        changed = False
        for s in sorted(out_warps):
            if s in placed_set or s in entrance or not wanted(s):
                continue
            outs = sorted((d, dx, dy) for (x, y, d, dx, dy) in out_warps[s] if d in placed_set)
            if not outs:
                outs = sorted(entrance[d] for (x, y, d, dx, dy) in out_warps[s] if d in entrance)
            if outs:
                entrance[s] = outs[0]
                extra.add(s)
                q.append(s)
                spread()
                changed = True
    for (s, x, y, d, dx, dy) in sorted(NPC_WARPS):
        if d in placed_set or d in entrance or d == s or d in ALIASES:
            continue
        if s in placed_set:
            entrance[d] = (s, x, y)
        elif s in entrance:
            entrance[d] = entrance[s]
        else:
            continue
        extra.add(d)
        q.append(d)
        spread()
    for d in extra:
        if not wanted(d):
            del entrance[d]

    w = sys.stdout.write
    w("# PlayRO mE world atlas, generated by tools/gen/world_atlas.py (do not edit by hand: change FIXES there)\n")
    w("# K kx ox ky oy             the painted kRO map: image px = k * world + o\n")
    w("# M map w h X Y kind        an atlas map: gat size, its top-left in world cells (y down); cell (cx, cy) is\n")
    w("#                           world (X + cx, Y + h - cy); kind T town, F field, D dungeon, I interior, O other\n")
    w("# Z map w h kind            a map off the atlas: its gat size and kind\n")
    w("# E map atlasmap x y        where a dungeon/interior's warp chain starts on the atlas\n")
    w("# A map base                an era alternate or copy, drawn at its base map's place\n")
    w("# W map x y dest dx dy      a warp\n")
    w("# N map x y kind name       an NPC (kind: K Kafra, P warper, N other)\n")
    w("# sr: A@mod, W@mod, S@mod and an N line's kind@mod: there only with that PlayRO server mod\n")
    w("# S map mobid count boss name  monster spawns\n")
    w("# R x y name                a region label (world cells)\n")
    w("# L x y w h art seed name   a land off the continent (wl): its frame in world cells (its maps are M lines inside\n")
    w("#                           it), kRO's painted inset (localizing image n, panel q: n:q; - none), its main town\n")
    w(f"K {kx:.6f} {ox:.3f} {ky:.6f} {oy:.3f}\n")
    town = set(TOWNS)
    for n in placed:
        ww, hh = size(n)
        kind = "F" if n in land_pos and "fild" in n else kind_of(n, town)
        w(f"M {n} {ww} {hh} {pos[n][0]:.0f} {pos[n][1]:.0f} {kind}\n")
    for (label, x, y, fw, fh, art, seed) in lands:
        w(f"L {x:.0f} {y:.0f} {fw:.0f} {fh:.0f} {art} {seed} {label}\n")
    used = set(placed)
    for s, x, y, d, dx, dy in warps:
        used.add(s)
        used.add(d)
    for mp, *_ in npcs:
        used.add(mp)
    for mp, *_ in mobs:
        used.add(mp)
    for n in sorted(used - placed_set):
        s = size(n)
        if s:
            w(f"Z {n} {s[0]} {s[1]} {kind_of(ALIASES.get(n, n), town)}\n")
    for d in sorted(entrance):
        n, x, y = entrance[d]
        w(f"E {d} {n} {x} {y}\n")
    for k, v in sorted(ALIASES.items()):
        w(f"{tagged('A', ALIAS_MODS.get(k))} {k} {v}\n")
    seen = set()
    for s, x, y, d, dx, dy in warps:
        key = (s, x, y, d)
        if key in seen:
            continue
        seen.add(key)
        w(f"{tagged('W', WARP_MODS.get(key))} {s} {x} {y} {d} {dx} {dy}\n")
    seen = set()
    for mp, x, y, label, sprite, mod in npcs:
        nm = clean_npc_name(label)
        if not nm or not size(mp):
            continue
        kind = "K" if "KAFRA" in sprite.upper() or nm.startswith("Kafra") else ("P" if nm.lower().startswith("warper") else "N")
        key = (mp, nm)
        if key in seen:
            continue
        seen.add(key)
        w(f"N {mp} {x} {y} {kind}{'@' + mod if mod else ''} {nm}\n")
    agg = defaultdict(int)
    boss = {}
    for mp, nm, mid, cnt, b in mobs:
        if not size(mp):
            continue
        agg[(mp, mid)] += cnt
        boss[(mp, mid)] = boss.get((mp, mid), False) or b
    lineno = {}
    for mp, nm, mid, cnt, b in mobs:
        if nm.startswith("--") or not nm.strip():
            nm = names.get(mid, nm)
        lineno.setdefault(mid, nm)
    for (mp, mid), cnt in sorted(agg.items()):
        nm = names.get(mid) or lineno.get(mid) or str(mid)
        mods = MOB_MODS.get((mp, mid), {None})
        w(f"{tagged('S', next(iter(mods)) if len(mods) == 1 else None)} {mp} {mid} {cnt} {1 if boss[(mp, mid)] else 0} {nm}\n")
    for label, maps in REGIONS:
        pts = [(pos[m][0] + size(m)[0] / 2, pos[m][1] + size(m)[1] / 2) for m in maps if m in pos]
        if pts:
            w(f"R {sum(p[0] for p in pts) / len(pts):.0f} {sum(p[1] for p in pts) / len(pts):.0f} {label}\n")
    print(f"placed {len(continent)} maps ({sum(1 for n in continent if n in rects)} with kRO rects), {len(pairs)} edge portals, "
          f"{len(stitched)} stitched, {len(lands)} lands ({len(land_pos)} maps), "
          f"{len(entrance)} entrances, {len(warps)} warps, {len(npcs)} npcs, {len(agg)} spawns; painted k {kx:.4f} {ky:.4f}",
          file=sys.stderr)


if __name__ == "__main__":
    main()
