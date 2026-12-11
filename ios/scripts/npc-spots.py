#!/usr/bin/env python3
"""PlayRO ap: free cells for an NPC beside another one, checked against the cells and every NPC the server loads.

Reads the npc files the map server loads (the packaged server's conf: npc/re/scripts_main.conf and
conf/import/map_conf.txt, plus ios/server-data/scripts_custom.append.txt and map_conf.append.txt; a file under
ios/server-data/npc wins over the packaged copy) and the map caches (db/, db/re/, ios/server-data/db/import/).

A cell is free when it is walkable, in the same walk area as the anchor NPC's nearest walkable cell, no NPC stands
on it or on a cell next to it (8 neighbours), it is outside every warp's and touch NPC's trigger area (plus one
cell), and (with --skip) it is not one of the given NPC's own cells.

  npc-spots.py near NPC_UNIQUE [--skip UNIQUE_PREFIX] [--max R]
        for each placed copy of NPC_UNIQUE (its name after '#'/'::', e.g. Healer#prh_alb or a prefix like
        'Healer#prh'), the free cells nearest it (distance 2 first)
  npc-spots.py check FILE [--skip UNIQUE_PREFIX]
        every placed NPC in FILE: is its cell free (ignoring NPCs whose unique name starts with --skip)?
        exit status 1 when one is not

Usage: python3 ios/scripts/npc-spots.py [--server DIR] near 'Healer#prh' --skip 'Appraiser#'
"""

import argparse
import os
import re
import struct
import sys
import zlib

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OVERLAY = os.path.join(ROOT, "ios", "server-data")

ap = argparse.ArgumentParser()
ap.add_argument("--server", default=os.path.join(ROOT, "build", "app-sim", "nostalRE.app", "server"))
ap.add_argument("cmd", choices=("near", "check"))
ap.add_argument("what")
ap.add_argument("--skip", default=None)
ap.add_argument("--max", type=int, default=4)
args = ap.parse_args()
SERVER = args.server


def path_of(rel):
    o = os.path.join(OVERLAY, rel)
    return o if rel.startswith("npc/") and os.path.exists(o) else os.path.join(SERVER, rel)


def conf_lines(full):
    for line in open(full, encoding="latin-1"):
        line = line.split("//")[0].strip()
        m = re.match(r"^(npc|import|delnpc)\s*:\s*(\S+)", line)
        if m:
            yield m.groups()


def conf_files(full, out, seen):
    if full in seen or not os.path.exists(full):
        return
    seen.add(full)
    for kind, arg in conf_lines(full):
        if kind == "npc":
            if arg not in out:
                out.append(arg)
        elif kind == "delnpc":
            out[:] = [f for f in out if f != arg]
        elif kind == "import":
            conf_files(path_of(arg), out, seen)


FILES = []
seen = set()
conf_files(os.path.join(SERVER, "conf/import/map_conf.txt"), FILES, seen)
conf_files(os.path.join(OVERLAY, "map_conf.append.txt"), FILES, seen)
conf_files(os.path.join(SERVER, "npc/re/scripts_main.conf"), FILES, seen)
conf_files(os.path.join(OVERLAY, "scripts_custom.append.txt"), FILES, seen)

CACHE = {}
for p in (os.path.join(SERVER, "db/map_cache.dat"), os.path.join(SERVER, "db/re/map_cache.dat"),
          os.path.join(OVERLAY, "db/import/map_cache.dat")):
    if not os.path.exists(p):
        continue
    data = open(p, "rb").read()
    count = struct.unpack_from("<H", data, 4)[0]
    off = 8
    for _ in range(count):
        name = data[off:off + 12].split(b"\0")[0].decode()
        xs, ys, length = struct.unpack_from("<hhi", data, off + 12)
        off += 20
        CACHE[name] = (xs, ys, zlib.decompress(data[off:off + length]))
        off += length


def walkable(mp, x, y):
    xs, ys, c = CACHE[mp]
    return 0 <= x < xs and 0 <= y < ys and c[x + y * xs] in (0, 3)


AREAS = {}


def area(mp, x, y):
    """The 8-connected walk area id of (x, y) on mp (flood fill, cached per map)"""
    if mp not in AREAS:
        AREAS[mp] = {}
    a = AREAS[mp]
    if (x, y) in a:
        return a[(x, y)]
    if not walkable(mp, x, y):
        return None
    ident = (x, y)
    stack = [(x, y)]
    a[(x, y)] = ident
    while stack:
        cx, cy = stack.pop()
        for dx in (-1, 0, 1):
            for dy in (-1, 0, 1):
                n = (cx + dx, cy + dy)
                if n not in a and walkable(mp, *n):
                    a[n] = ident
                    stack.append(n)
    return ident


# --- every NPC and warp: (map, x, y, unique, trigger xs, ys, file)
HEADER = re.compile(r"^([A-Za-z0-9_@-]+),(\d+),(\d+)(?:,\d+)?\t(script|shop|cashshop|itemshop|pointshop|marketshop|"
                    r"warp2?|duplicate\([^)]*\))\t([^\t]+)\t([^\t\n]*)")
NPCS = []
for f in FILES:
    full = path_of(f)
    if not os.path.exists(full):
        continue
    for line in open(full, encoding="latin-1"):
        m = HEADER.match(line)
        if not m:
            continue
        mp, x, y, kind, name, rest = m.groups()
        uniq = name.split("::")[-1].strip()
        txs = tys = 0
        parts = rest.split(",")
        if kind.startswith("warp"):
            if len(parts) >= 2 and parts[0].strip().isdigit():
                txs, tys = int(parts[0]), int(parts[1])
        elif kind == "script" or kind.startswith("duplicate"):
            if len(parts) >= 3 and parts[1].strip().lstrip("-").isdigit() and parts[2].strip().lstrip("-").isdigit():
                txs, tys = max(0, int(parts[1])), max(0, int(parts[2]))
        NPCS.append((mp, int(x), int(y), uniq, txs, tys, kind, f, name))


def blocked(mp, x, y, skip):
    """Why (x, y) on mp is not free for a new NPC, else None"""
    if mp not in CACHE:
        return "no cells"
    if not walkable(mp, x, y):
        return "not walkable"
    for nmp, nx, ny, uniq, txs, tys, kind, f, full in NPCS:
        if nmp != mp or (skip and (uniq.startswith(skip) or full.startswith(skip))):
            continue
        if not kind.startswith("warp") and max(abs(nx - x), abs(ny - y)) <= 1:
            return f"next to {uniq} at {nx},{ny} ({f})"
        if (txs or tys or kind.startswith("warp")) and abs(nx - x) <= txs + 1 and abs(ny - y) <= tys + 1:
            return f"in the trigger area of {uniq} at {nx},{ny} ({f})"
    return None


def nearest_walkable(mp, x, y):
    for r in range(0, 6):
        for dx in range(-r, r + 1):
            for dy in range(-r, r + 1):
                if max(abs(dx), abs(dy)) == r and walkable(mp, x + dx, y + dy):
                    return x + dx, y + dy
    return None


if args.cmd == "near":
    bad = 0
    for mp, x, y, uniq, *_ in NPCS:
        if not (uniq == args.what or uniq.startswith(args.what)) or "," in uniq:
            continue
        if mp not in CACHE:
            print(f"{uniq}\t{mp},{x},{y}\tno cells")
            bad += 1
            continue
        home = nearest_walkable(mp, x, y)
        want = area(mp, *home) if home else None
        found = []
        for r in range(2, args.max + 1):
            ring = sorted(((dx * dx + dy * dy, x + dx, y + dy) for dx in range(-r, r + 1) for dy in range(-r, r + 1)
                           if max(abs(dx), abs(dy)) == r))
            for _, cx, cy in ring:
                if not blocked(mp, cx, cy, args.skip) and area(mp, cx, cy) == want:
                    found.append(f"{cx},{cy}")
            if found:
                break
        print(f"{uniq}\t{mp},{x},{y}\t" + (" ".join(found[:8]) if found else "none"))
        bad += not found
    sys.exit(1 if bad else 0)
else:
    bad = 0
    for line in open(args.what, encoding="latin-1"):
        m = HEADER.match(line)
        if not m:
            continue
        mp, x, y, kind, name, _ = m.groups()
        why = blocked(mp, int(x), int(y), args.skip)
        print(f"{name.split('::')[-1]}\t{mp},{x},{y}\t{why or 'free'}")
        bad += why is not None
    print(f"{bad} not free" if bad else "all free")
    sys.exit(1 if bad else 0)
