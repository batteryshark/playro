#!/usr/bin/env python3
"""PlayRO mw: the minimap's red exit dots against the warps the server loads, both ways.

Playtest (d57): "Geffen dungeon B3 has a red dot to go down, but I can't get to B4 ... a lot of them like this where it
shows a dot on the map but there's nothing there, or conversely ... it doesn't show a dot and there is something
there." kRO paints the exits into each map's minimap image (data/texture/유저인터페이스/map/<map>.bmp: PlayRO's
extra-data first, then the game's data.grf); the client shows the image as it is. This compares, for every map the
server loads that has a minimap:

  dots    the red dots in the image (ios/scripts/warp-exits-check.py's reading: 252,4,4 blobs of 30+ pixels, at most
          16 across, mostly filled), in cells with the minimap window's own mapping (the map's larger side fits the
          square image, centred: minimap_window.rs cell_to_uv)
  warps   the warp NPCs the server loads between two loaded maps (npc/re/scripts_main.conf and ios/server-data's
          appends: world_atlas.py's reader) with the PlayRO mod of their file, and script NPCs with a `warp` in them

A dot matches a warp within NEAR cells (EDGE_NEAR when the dot is near the image's border, where kRO paints a way
out at the edge). Then:

  dot, no warp           DEAD: the client covers it (minimap_dots.txt row `X map x y r rgb`)
  dot, only a mod's warp the client covers it while that mod is off or absent (`X@mod ...`), so a warp behind a
                         Server Rules switch shows only while it works
  warp, no dot           NODOT: the client draws its own warp marker for every warp of world.txt anyway

Writes client's lib/game/src/navigation/minimap_dots.txt (--client) and, with --md, the mismatch list.
Usage: minimap-warps.py [--client CHECKOUT] [--grf data.grf] [--md OUT.md] [--map MAP ...]
"""
import argparse
import importlib.util
import os
import re
import struct
import sys
from collections import Counter, defaultdict

P = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
NEAR, EDGE, EDGE_NEAR = 20, 40, 40
MINIMAP = "data/texture/유저인터페이스/map/{}.bmp"
MAGENTA = (255, 0, 255)


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def is_red(c):
    r, g, b = c
    return r >= 230 and g <= 40 and b <= 40


def reddish(c):
    """a dot's pixel or its anti-aliased rim (dark or pale red)"""
    r, g, b = c
    return r >= 120 and g <= 90 and b <= 90 and r >= g + 60


def decode_bmp(data):
    """(w, h, pixels[y][x] = (r, g, b)), top row first; None for a format we don't read"""
    off = struct.unpack_from("<I", data, 10)[0]
    w, h, _, bpp = struct.unpack_from("<iiHH", data, 18)
    ncol = struct.unpack_from("<I", data, 46)[0] or (1 << bpp if bpp <= 8 else 0)
    hdr = 14 + struct.unpack_from("<I", data, 14)[0]
    pal = [(data[hdr + 4 * i + 2], data[hdr + 4 * i + 1], data[hdr + 4 * i]) for i in range(ncol)] if bpp <= 8 else None
    if bpp not in (8, 24, 32):
        return None
    stride = ((w * bpp + 31) // 32) * 4
    ah = abs(h)
    px = [None] * ah
    for row in range(ah):
        y = ah - 1 - row if h > 0 else row
        base = off + row * stride
        if bpp == 8:
            px[y] = [pal[v] for v in data[base:base + w]]
        else:
            n = bpp // 8
            px[y] = [(data[base + x * n + 2], data[base + x * n + 1], data[base + x * n]) for x in range(w)]
    return w, ah, px


def find_dots(img, mw, mh):
    """the exit dots: [(cell x, cell y, radius in cells, cover rgb or None, (px, py) image centre)]"""
    iw, ih, px = img
    red = {(x, y) for y in range(ih) for x in range(iw) if is_red(px[y][x])}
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
        x0, x1, y0, y1 = min(xs), max(xs), min(ys), max(ys)
        bw, bh = x1 - x0 + 1, y1 - y0 + 1
        if len(blob) < 30 or bw > 16 or bh > 16 or len(blob) < 0.6 * bw * bh:
            continue  # not a dot: red paint, a line
        cxp, cyp = sum(xs) / len(xs), sum(ys) / len(ys)
        # the cover: the commonest colour just outside the dot and its rim, the transparent key last
        ring = Counter()
        for y in range(y0 - 4, y1 + 5):
            for x in range(x0 - 4, x1 + 5):
                if not (0 <= x < iw and 0 <= y < ih) or (x0 - 1 <= x <= x1 + 1 and y0 - 1 <= y <= y1 + 1):
                    continue
                c = px[y][x]
                if not reddish(c):
                    ring[c] += 1
        solid = [c for c, _ in ring.most_common() if c != MAGENTA]
        cover = solid[0] if solid else None
        u0, v0 = 0.5 - mw / span / 2, 0.5 - mh / span / 2
        cx = (cxp + 0.5) / iw * span - u0 * span
        cy = mh - ((cyp + 0.5) / ih * span - v0 * span)
        r = (max(bw, bh) / 2 + 1.5) / iw * span
        out.append((cx, cy, r, cover, (round(cxp), round(cyp))))
    return out


HEAD = re.compile(r"^([A-Za-z0-9_@.\-]+),(\d+),(\d+)(?:,\d+)?\t+(script|duplicate\(([^)]*)\))\t+([^\t]+)\t")
FUNC = re.compile(r"^function\t+script\t+([^\t{]+)")
WARPS = re.compile(r"\b(?:warp|warpparty|warpchar|instance_enter)\b\s*[(\"'.]")
CALLS = re.compile(r"callfunc\s*\(?\s*\"([^\"]+)\"")


def script_portals(files):
    """map -> {(x, y)}: script NPCs that send you somewhere: a `warp` in their body, in a function they call (one
    level: F_ClockTowerGate...), or in the NPC they duplicate"""
    bodies, funcs, cur = {}, {}, None  # npc key -> [map, x, y, text]; function -> text
    dups = []
    for path in files:
        for line in open(path, encoding="latin-1").read().splitlines():
            if line.lstrip().startswith("//"):
                continue
            m = HEAD.match(line)
            if m:
                key = m.group(6).split("::")[-1].strip()
                if m.group(5):
                    dups.append((m.group(1).lower(), int(m.group(2)), int(m.group(3)), m.group(5).strip()))
                    cur = None
                    continue
                cur = bodies.setdefault(key, [m.group(1).lower(), int(m.group(2)), int(m.group(3)), []])[3]
                cur.append(line)
                continue
            f = FUNC.match(line)
            if f:
                cur = funcs.setdefault(f.group(1).strip(), [])
                continue
            if line.startswith("-\t"):
                key = line.split("\t")[2].split("::")[-1].strip() if line.count("\t") >= 2 else ""
                cur = bodies.setdefault(key, ["-", 0, 0, []])[3]
                continue
            if cur is not None:
                cur.append(line)
    warping_funcs = {n for n, t in funcs.items() if WARPS.search("\n".join(t))}

    def warps(text):
        return bool(WARPS.search(text)) or any(c in warping_funcs for c in CALLS.findall(text))
    out = defaultdict(set)
    warping = set()
    for key, (mp, x, y, t) in bodies.items():
        if warps("\n".join(t)):
            warping.add(key)
            if mp != "-":
                out[mp].add((x, y))
    for mp, x, y, src in dups:
        if src in warping:
            out[mp].add((x, y))
    return out


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", default=os.path.join(P, "client"))
    ap.add_argument("--grf", default=os.path.join(P, "data/client/data.grf"))
    ap.add_argument("--md")
    ap.add_argument("--map", nargs="*")
    a = ap.parse_args()

    wc = load("warp_exits_check", os.path.join(P, "ios/scripts/warp-exits-check.py"))
    wa = wc.load_atlas_module(a.client)
    files = wa.resolve_scripts(os.path.join(P, "server"), os.path.join(P, "ios/server-data"))
    loaded = wc.loaded_maps()
    cache = wc.map_caches()
    grf = wa.Grf(a.grf)
    extra = os.path.join(P, "data/era-maps")
    only = set(m.lower() for m in a.map) if a.map else None
    hints = wc.unloaded_warps(files)

    # the warps, with their file's mod (None: stock)
    warps = defaultdict(list)  # map -> [(x, y, xs, ys, dest, dx, dy, mod)]
    for path in files:
        for line in open(path, encoding="latin-1").read().splitlines():
            line = re.sub(r"/\*.*?\*/", "", line).split("//")[0].rstrip()
            m = wc.WARP.match(line)
            if not m:
                continue
            mp, x, y, xs, ys, dest, dx, dy = m.groups()
            mp, dest = mp.lower(), dest.lower()
            if mp in loaded and dest in loaded and mp in cache and dest in cache:
                mod = wa.npc_mod(path, mp, m.group(0).split("\t")[2] if m.group(0).count("\t") >= 2 else "")
                warps[mp].append((int(x), int(y), int(xs), int(ys), dest, int(dx), int(dy), mod))
    npc_on = script_portals(files)
    world = set()
    for line in open(os.path.join(a.client, "lib/game/src/navigation/world.txt")):
        if line.startswith("M "):
            world.add(line.split()[1])

    rows, dead, nodot, modded, painted = [], [], [], [], []
    maps_with_image = 0
    for mp in sorted(loaded):
        if (only and mp not in only) or mp not in cache:
            continue
        w, h = cache[mp][0], cache[mp][1]
        ep = os.path.join(extra, MINIMAP.format(mp))
        data = open(ep, "rb").read() if os.path.exists(ep) else (grf.read(MINIMAP.format(mp)) if grf.has(MINIMAP.format(mp)) else None)
        if not data:
            continue
        img = decode_bmp(data)
        if img is None:
            continue
        maps_with_image += 1
        dots = find_dots(img, w, h)
        matched = set()
        for cx, cy, r, cover, pix in dots:
            near = EDGE_NEAR if min(cx, cy, w - 1 - cx, h - 1 - cy) <= EDGE else NEAR
            ws = [i for i, wp in enumerate(warps[mp]) if abs(wp[0] - cx) <= near and abs(wp[1] - cy) <= near]
            if ws:
                # the dot is its nearest warp's (and that warp's twins to the same place: a wide exit of several
                # NPCs); the client draws no mark of its own there
                k = min(ws, key=lambda i: (warps[mp][i][0] - cx) ** 2 + (warps[mp][i][1] - cy) ** 2)
                for i in ws:
                    if warps[mp][i][4] == warps[mp][k][4] and i not in matched:
                        matched.add(i)
                        painted.append(f"P {mp} {warps[mp][i][0]} {warps[mp][i][1]}")
            npc = any(abs(x - cx) <= near and abs(y - cy) <= near for x, y in npc_on[mp])
            mods = {warps[mp][i][7] for i in ws}
            reach = mp in world
            if ws and None in mods or npc:
                continue
            if cover is None:
                kind = "keep"  # on the transparent key only: nothing to paint over with
            else:
                kind = None
            if ws:
                mod = sorted(m for m in mods if m)[0]
                modded.append((mp, round(cx), round(cy), mod, [warps[mp][i][4] for i in ws], reach))
                tag = f"X@{mod}"
            else:
                h_ = sorted({(d, f) for x, y, d, dx, dy, f in hints[mp] if abs(x - cx) <= near and abs(y - cy) <= near})
                dead.append((mp, round(cx), round(cy), h_, reach, kind))
                tag = "X"
            if cover is not None:
                rows.append(f"{tag} {mp} {cx:.1f} {cy:.1f} {r:.1f} {cover[0]:02x}{cover[1]:02x}{cover[2]:02x}")
        for i, wp in enumerate(warps[mp]):
            if i not in matched:
                nodot.append((mp, wp[0], wp[1], wp[4], wp[7], mp in world))

    out = os.path.join(a.client, "lib/game/src/navigation/minimap_dots.txt")
    if not only:
        with open(out, "w") as f:
            f.write("# PlayRO mw: minimap exit dots the client covers. GENERATED by ios/scripts/minimap-warps.py (play-ro\n"
                    "# repo) from the minimap images and the server's warps; do not edit.\n"
                    "# X map x y r rgb      a painted dot with no warp: always covered (cells: centre and radius; the\n"
                    "#                      colour around it)\n"
                    "# X@mod map x y r rgb  a dot whose only warp is a PlayRO mod's: covered while the mod is off or absent\n"
                    "# P map x y            a warp (its NPC's cell) kRO paints a dot for: the client adds no mark of its own\n")
            f.write("\n".join(rows + sorted(set(painted))) + "\n")
        print(f"{out}: {len(rows)} covers")

    print(f"maps with a minimap: {maps_with_image}; dead dots {len(dead)} ({sum(1 for d in dead if d[4])} on routable maps), "
          f"dots of a mod's warp {len(modded)}, warps without a dot {len(nodot)} ({sum(1 for d in nodot if d[5])} on routable maps)")
    if a.md:
        L = []
        L.append(f"Maps with a minimap the server loads: **{maps_with_image}**.\n")
        L.append(f"- Dots with no warp: **{len(dead)}** ({sum(1 for d in dead if d[4])} on maps the route finder knows); "
                 f"covered by the client: {sum(1 for d in dead if d[5] is None)}")
        L.append(f"- Dots whose only warp is a PlayRO mod's (covered while it is off): **{len(modded)}**")
        L.append(f"- Warps with no dot: **{len(nodot)}** ({sum(1 for d in nodot if d[5])} on maps the route finder knows); "
                 "the client marks every warp itself\n")
        L.append("### Dots with no warp\n")
        L.append("| Map | Cell | rAthena has | Routable |\n|---|---|---|---|")
        for mp, x, y, h_, reach, kind in dead:
            hint = "; ".join(f"to {d} in {f}" for d, f in h_) or "nothing"
            L.append(f"| {mp} | {x},{y} | {hint} | {'yes' if reach else 'no'}{' (not covered: on the transparent key)' if kind else ''} |")
        L.append("\n### Dots whose only warp is a PlayRO mod's\n")
        L.append("| Map | Cell | Mod | To |\n|---|---|---|---|")
        for mp, x, y, mod, dests, reach in modded:
            L.append(f"| {mp} | {x},{y} | {mod} | {', '.join(sorted(set(dests)))} |")
        L.append("\n### Warps with no dot\n")
        L.append("| Map | Warp cell | To | Mod | Routable |\n|---|---|---|---|---|")
        for mp, x, y, dest, mod, reach in nodot:
            L.append(f"| {mp} | {x},{y} | {dest} | {mod or ''} | {'yes' if reach else 'no'} |")
        open(a.md, "w").write("\n".join(L) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
