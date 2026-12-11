#!/usr/bin/env python3
"""PlayRO wx: exits you can see but not take. For every map the server loads it compares

  drawn   the red exit dots painted on the map's minimap image (data/texture/유저인터페이스/map/<map>.bmp: PlayRO's
          extra-data first, then the game's data.grf; kRO paints them into the bitmap, the client shows it as is),
          and the exits the client's own tables draw (world_atlas/atlas.txt and navigation/world.txt W lines)
  loaded  the warps the map server loads (npc/re/scripts_main.conf and its imports, then ios/server-data's
          map_conf.append.txt and scripts_custom.append.txt, as package.sh appends them: world_atlas.py's reader),
          and script NPCs on the map with a `warp "map",x,y` in them (a guard or a touch area that sends you on)
  cells   the map server's cells (db/re/map_cache.dat, then ios/server-data/db/import/map_cache.dat)

and reports:
  DOT     a painted exit with no loaded warp (or warping NPC) within NEAR cells
  STALE   a W line of atlas.txt / world.txt with no loaded warp at that cell (the client draws a dead exit)
  WALL    a loaded warp whose whole touch area is unwalkable (nothing to step on)
  CUT     a loaded warp whose touch area is walkable but in no walk area you can arrive in (no warp, Kafra, warper
          or script warp lands there, and no other reachable warp of the map leads there)
Usage: warp-exits-check.py [--client CHECKOUT] [--grf data.grf] [--map MAP ...] [--quiet]
A DOT says what rAthena has near it: a Renewal line commented out (and whether its other map loads at all), a
pre-renewal or unloaded file's line, or nothing (art with no warp in any data: often an exit made by a quest NPC or
a map kRO reworked). Exit 1 when anything is reported (with --map: a clean bill for those maps)."""
import argparse
import importlib.util
import os
import re
import struct
import sys
import zlib
from collections import defaultdict

P = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
NEAR = 20  # cells: a dot (about 4 cells across on a 400-cell map) to its warp's centre
EDGE, EDGE_NEAR = 40, 40  # a dot this close to the border marks the way out on that side: looser, as kRO paints
                          # it at the image's edge rather than on the warp's cell
MINIMAP = "data/texture/유저인터페이스/map/{}.bmp"
DOT_COLOUR = lambda r, g, b: r >= 230 and g <= 40 and b <= 40  # kRO's exit dot is 252,4,4



def load_atlas_module(client):
    path = os.path.join(client, "tools/gen/world_atlas.py")
    spec = importlib.util.spec_from_file_location("world_atlas", path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def map_caches():
    maps = {}
    for p in (os.path.join(P, "server/db/map_cache.dat"), os.path.join(P, "server/db/re/map_cache.dat"),
              os.path.join(P, "ios/server-data/db/import/map_cache.dat")):
        if not os.path.exists(p):
            continue
        data = open(p, "rb").read()
        count = struct.unpack_from("<H", data, 4)[0]
        off = 8
        for _ in range(count):
            name = data[off:off + 12].split(b"\0")[0].decode()
            xs, ys, length = struct.unpack_from("<hhi", data, off + 12)
            off += 20
            maps[name] = (xs, ys, data[off:off + length])
            off += length
    return maps


def loaded_maps():
    out = set()
    for f in ("server/conf/maps_athena.conf", "ios/server-data/map_conf.append.txt"):
        for line in open(os.path.join(P, f), encoding="latin-1"):
            m = re.match(r"\s*map:\s*(\S+)", line)
            if m:
                out.add(m.group(1).lower())
    return out


class Cells:
    """A map's walkable cells (gat 0 and 3) and 4-connected walk areas (rAthena moves diagonally only past two
    walkable sides, so 4-connected is what can be walked)"""

    def __init__(self, entry):
        self.w, self.h, blob = entry
        self.c = zlib.decompress(blob)
        self.area = [-1] * (self.w * self.h)
        n = 0
        for i in range(self.w * self.h):
            if self.area[i] != -1 or self.c[i] not in (0, 3):
                continue
            stack = [i]
            self.area[i] = n
            while stack:
                j = stack.pop()
                x, y = j % self.w, j // self.w
                for k, ok in ((j - 1, x > 0), (j + 1, x < self.w - 1), (j - self.w, y > 0), (j + self.w, y < self.h - 1)):
                    if ok and self.area[k] == -1 and self.c[k] in (0, 3):
                        self.area[k] = n
                        stack.append(k)
            n += 1

    def at(self, x, y):
        return self.area[y * self.w + x] if 0 <= x < self.w and 0 <= y < self.h else -1

    def areas_in(self, x, y, xs, ys):
        return {a for dy in range(-ys, ys + 1) for dx in range(-xs, xs + 1) if (a := self.at(x + dx, y + dy)) >= 0}

    def near_area(self, x, y, r=6):
        """the walk area where rAthena puts a warp's arrival (its cell, else the nearest walkable one)"""
        for d in range(r + 1):
            for dy in range(-d, d + 1):
                for dx in range(-d, d + 1):
                    if max(abs(dx), abs(dy)) == d and (a := self.at(x + dx, y + dy)) >= 0:
                        return a
        return -1


def read_bmp(data):
    off = struct.unpack_from("<I", data, 10)[0]
    w, h, _, bpp = struct.unpack_from("<iiHH", data, 18)
    ncol = struct.unpack_from("<I", data, 46)[0] or (1 << bpp if bpp <= 8 else 0)
    hdr = 14 + struct.unpack_from("<I", data, 14)[0]
    pal = [(data[hdr + 4 * i + 2], data[hdr + 4 * i + 1], data[hdr + 4 * i]) for i in range(ncol)] if bpp <= 8 else None
    stride = ((w * bpp + 31) // 32) * 4
    red = set()
    ah = abs(h)
    for row in range(ah):
        y = ah - 1 - row if h > 0 else row
        base = off + row * stride
        for x in range(w):
            if bpp == 8:
                r, g, b = pal[data[base + x]]
            elif bpp in (24, 32):
                q = base + x * (bpp // 8)
                b, g, r = data[q], data[q + 1], data[q + 2]
            else:
                return w, ah, set()
            if DOT_COLOUR(r, g, b):
                red.add((x, y))
    return w, ah, red


def dots(data, mw, mh):
    """the exit dots' centres in map cells (kRO fits the map's larger side to the square image and centres it)"""
    iw, ih, red = read_bmp(data)
    seen, out = set(), []
    span = max(mw, mh)
    for p in sorted(red):
        if p in seen:
            continue
        blob, stack = [], [p]
        seen.add(p)
        while stack:
            x, y = stack.pop()
            blob.append((x, y))
            for q in ((x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)):
                if q in red and q not in seen:
                    seen.add(q)
                    stack.append(q)
        xs = [b[0] for b in blob]
        ys = [b[1] for b in blob]
        bw, bh = max(xs) - min(xs) + 1, max(ys) - min(ys) + 1
        if len(blob) < 30 or bw > 16 or bh > 16 or len(blob) < 0.6 * bw * bh:
            continue  # not a dot: red paint, a line
        px, py = sum(xs) / len(xs), sum(ys) / len(ys)
        u0, v0 = 0.5 - mw / span / 2, 0.5 - mh / span / 2
        cx = (px + 0.5) / iw * span - u0 * span
        cy_top = (py + 0.5) / ih * span - v0 * span
        out.append((round(cx), round(mh - cy_top)))
    return out


SCRIPT_HEAD = re.compile(r"^([A-Za-z0-9_@.\-]+),(\d+),(\d+)(?:,\d+)?\t+(script|duplicate\([^)]*\))\t+([^\t]+)\t")
SCRIPT_WARP = re.compile(r'\bwarp\s*\(?\s*"([A-Za-z0-9_@.\-]+)"\s*,\s*(\d+)\s*,\s*(\d+)')
# any map name in quotes followed by two numbers: a place a script sends you (callfunc "F_ClockTowerGate",...,
# "c_tower4",185,44; the warper's F_PRW_Add; savepoints)
SCRIPT_PLACE = re.compile(r'"([A-Za-z0-9_@.\-]+)"\s*,\s*(\d+)\s*,\s*(\d+)\b')


def script_warps(files):
    """(npc map, x, y) of script NPCs that warp, and every scripted warp's (map, x, y) destination"""
    npcs, dests, cur = [], [], None
    for path in files:
        try:
            lines = open(path, encoding="latin-1").read().splitlines()
        except OSError:
            continue
        for line in lines:
            if line.lstrip().startswith("//"):
                continue
            m = SCRIPT_HEAD.match(line)
            if m:
                cur = (m.group(1).lower(), int(m.group(2)), int(m.group(3)))
            elif line.startswith("-\t") or line.startswith("function\t"):
                cur = None
            for w in SCRIPT_WARP.finditer(line):
                if cur:
                    npcs.append(cur)
            for w in SCRIPT_PLACE.finditer(line):
                dests.append((w.group(1).lower(), int(w.group(2)), int(w.group(3))))
    return npcs, dests


WARP = re.compile(r"^([A-Za-z0-9_@.\-]+),(\d+),(\d+)(?:,\d+)?\t+warp2?\t+[^\t]+\t+\s*(\d+),(\d+),([A-Za-z0-9_@.\-]+),(\d+),(\d+)")


def load_warps(files):
    """the loaded warps: (map, x, y, xs, ys, dest, dx, dy); a trailing // or /* */ comment is fine (world_atlas.py's
    reader drops those lines)"""
    out = []
    for path in files:
        for line in open(path, encoding="latin-1").read().splitlines():
            line = re.sub(r"/\*.*?\*/", "", line).split("//")[0].rstrip()
            m = WARP.match(line)
            if m:
                mp, x, y, xs, ys, dest, dx, dy = m.groups()
                out.append((mp.lower(), int(x), int(y), int(xs), int(ys), dest.lower(), int(dx), int(dy)))
    return out


def unloaded_warps(files):
    """warp lines in rAthena's npc tree that the server does not load (commented out, pre-re, unloaded files):
    the hint for a DOT ("official data has it")"""
    root = os.path.join(P, "server/npc")
    loaded = set(os.path.realpath(f) for f in files)
    out = defaultdict(list)
    for d, _, names in os.walk(root):
        for n in names:
            if not n.endswith(".txt"):
                continue
            path = os.path.join(d, n)
            for line in open(path, encoding="latin-1").read().splitlines():
                commented = line.lstrip().startswith("//")
                if os.path.realpath(path) in loaded and not commented:
                    continue
                m = WARP.match(re.sub(r"^\s*//\s*", "", line))
                if m:
                    mp, x, y, xs, ys, dest, dx, dy = m.groups()
                    rel = os.path.relpath(path, os.path.join(P, "server"))
                    out[mp.lower()].append((int(x), int(y), dest.lower(), int(dx), int(dy),
                                            rel + (" (commented out)" if commented else "")))
    return out


def client_lines(client):
    out = []
    src = os.path.join(client, "lib/game/src")
    for f in ("world_atlas/atlas.txt", "navigation/world.txt"):
        for line in open(os.path.join(src, f)):
            p = line.split()
            if not p or p[0] != "W":
                continue
            if f.startswith("world_atlas"):
                out.append((f, p[1], int(p[2]), int(p[3]), p[4]))
            else:
                out.append((f, p[1], int(p[2]), int(p[3]), p[5]))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", default=os.path.join(P, "client"))
    ap.add_argument("--grf", default=os.path.join(P, "data/client/data.grf"))
    ap.add_argument("--map", nargs="*")
    ap.add_argument("--quiet", action="store_true")
    a = ap.parse_args()

    wa = load_atlas_module(a.client)
    files = wa.resolve_scripts(os.path.join(P, "server"), os.path.join(P, "ios/server-data"))
    full = load_warps(files)
    warps = [(mp, x, y, dest, dx, dy) for mp, x, y, xs, ys, dest, dx, dy in full]
    spans = {(mp, x, y): (xs, ys) for mp, x, y, xs, ys, *_ in full}
    snpcs, sdests = script_warps(files)
    loaded = loaded_maps()
    cache = map_caches()
    grf = wa.Grf(a.grf)
    extra = os.path.join(P, "data/era-maps")
    only = set(m.lower() for m in a.map) if a.map else None

    cells = {}

    def cells_of(mp):
        if mp not in cells:
            cells[mp] = Cells(cache[mp]) if mp in cache else None
        return cells[mp]

    on_map = defaultdict(list)  # map -> [(x, y, dest, dx, dy)]
    for mp, x, y, dest, dx, dy in warps:
        if mp in loaded and dest in loaded:
            on_map[mp].append((x, y, dest, dx, dy))
    npc_on = defaultdict(list)
    for mp, x, y in snpcs:
        npc_on[mp].append((x, y))

    findings = []
    hints = unloaded_warps(files)

    # --- reachability: walk areas you can arrive in, spread through the map's own warps
    arrive = defaultdict(set)
    for mp, x, y, dest, dx, dy in warps:
        if dest in loaded and dest != mp and (c := cells_of(dest)):
            arrive[dest].add(c.near_area(dx, dy))
    for mp, x, y in sdests:
        if mp in loaded and (c := cells_of(mp)):
            arrive[mp].add(c.near_area(x, y))
    changed = True
    while changed:
        changed = False
        for mp, x, y, dest, dx, dy in warps:
            if dest != mp or mp not in loaded or not (c := cells_of(mp)):
                continue
            xs, ys = spans.get((mp, x, y), (1, 1))
            if c.areas_in(x, y, xs, ys) & arrive[mp]:
                b = c.near_area(dx, dy)
                if b not in arrive[mp]:
                    arrive[mp].add(b)
                    changed = True

    for mp in sorted(loaded):
        if only and mp not in only:
            continue
        c = cells_of(mp)
        if not c:
            continue
        # drawn dots
        data = None
        ep = os.path.join(extra, MINIMAP.format(mp))
        if os.path.exists(ep):
            data = open(ep, "rb").read()
        elif grf.has(MINIMAP.format(mp)):
            data = grf.read(MINIMAP.format(mp))
        if data:
            for x, y in dots(data, c.w, c.h):
                r = EDGE_NEAR if min(x, y, c.w - 1 - x, c.h - 1 - y) <= EDGE else NEAR
                near = [w for w in on_map[mp] if abs(w[0] - x) <= r and abs(w[1] - y) <= r]
                near_npc = [n for n in npc_on[mp] if abs(n[0] - x) <= r and abs(n[1] - y) <= r]
                if not near and not near_npc:
                    why = "painted exit, no loaded warp or warping NPC near"
                    h = sorted({(w[2], w[5]) for w in hints[mp] if abs(w[0] - x) <= r and abs(w[1] - y) <= r})
                    if h:
                        why += "; unloaded: " + ", ".join(f"to {d} in {f}" for d, f in h)
                    re_h = [d for d, f in h if f.startswith("npc/re/") and f.endswith("(commented out)")]
                    # (moc_fild20-22: the Ruined Morroc era's fields, not Renewal's)
                    if any(d in loaded and d in cache and not re.match(r"moc_fild2\d$", d) for d in re_h):
                        cls = "closed in Renewal, both maps load"
                    elif re_h:
                        cls = "closed in Renewal, the other map does not load"
                    elif h:
                        cls = "only in pre-renewal or unloaded files"
                    else:
                        cls = "no warp in rAthena's data"
                    findings.append(("DOT", mp, x, y, f"{why}  [{cls}]"))
        # loaded warps
        for x, y, dest, dx, dy in on_map[mp]:
            xs, ys = spans.get((mp, x, y), (1, 1))
            areas = c.areas_in(x, y, xs, ys)
            if not areas:
                findings.append(("WALL", mp, x, y, f"warp to {dest} {dx},{dy}: no walkable cell in its {2*xs+1}x{2*ys+1} touch area"))
            elif arrive[mp] and not (areas & arrive[mp]):
                findings.append(("CUT", mp, x, y, f"warp to {dest} {dx},{dy}: walk area {sorted(areas)} not reached from any arrival"))

    # --- the client's own drawn exits
    have = {(mp, x, y) for mp, x, y, *_ in warps}
    for f, mp, x, y, dest in client_lines(a.client):
        if only and mp not in only:
            continue
        if (mp, x, y) in have:
            continue
        # world.txt moves a warp onto its nearest walkable cell: accept a loaded warp within its touch span
        if any(w[2] == dest and abs(w[0] - x) <= 3 and abs(w[1] - y) <= 3 for w in on_map[mp]):
            continue
        findings.append(("STALE", mp, x, y, f"{f}: exit to {dest} with no loaded warp there"))

    counts, classes = defaultdict(int), defaultdict(int)
    for kind, mp, x, y, why in findings:
        if not a.quiet:
            print(f"{kind:5} {mp} {x},{y}: {why}")
        counts[kind] += 1
        if kind == "DOT":
            classes[why.rsplit("[", 1)[1].rstrip("]")] += 1
    print(f"maps checked: {len(only) if only else len(loaded)}; findings: {len(findings)} "
          f"({', '.join(f'{k} {v}' for k, v in sorted(counts.items())) or 'none'})")
    for k, v in sorted(classes.items(), key=lambda kv: -kv[1]):
        print(f"  DOT {k}: {v}")
    return 1 if findings else 0


if __name__ == "__main__":
    sys.exit(main())
