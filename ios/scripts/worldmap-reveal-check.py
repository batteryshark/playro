#!/usr/bin/env python3
"""PlayRO hg: world map places whose fog reveal can never fire (d57k).

The world map (lib/ui-component world_map_window.rs, fw's fog) lights a place once its map is in the visited list
(world_atlas::Explored: the map's key and its era base). Only an atlas map (an M line of
lib/game/src/world_atlas/atlas.txt) has a place of its own to light. A map off the atlas (a Z line) is drawn at its
way in (its E line: a cell on another atlas map), so standing on it shows "You: <name>" over that other map, which
stays dark until that other map is visited: right for a dungeon or a house, a gap for an outdoor field or town.

For every map you can stand on (a warp's destination, any server mod, a warper destination, or an atlas map) this
reports:
  GAP     an outdoor map (kind F or T) off the atlas with a warp to an outdoor atlas map: its visit lights nothing,
          and standing on it shows "You" over its way in, dark until that map is visited (tools/gen/world_atlas.py's
          stitch should have placed it; its stderr says why not)
  ALIAS   an era copy of an outdoor map whose base is not an atlas map (its visit lights nothing it stands for)
  NOTILE  an atlas map with no minimap image (data/era-maps, then data.grf): lit, but drawn blank close in
  ISLAND  an outdoor map off the atlas whose only warps lead indoors or to other maps off it (reached by a
          dungeon or a quest): no place on the world map and no "You" marker, nothing to reveal (informational)
  NOWAY   a dungeon/interior off the atlas with no way in from the atlas (never drawn; informational)
Usage: worldmap-reveal-check.py [--client CHECKOUT] [--grf data.grf] [--all]   (--all also prints ISLAND and NOWAY)
Exit 1 when a GAP, ALIAS or NOTILE is found."""
import argparse
import importlib.util
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", default=os.path.join(ROOT, "client"))
    ap.add_argument("--grf", default=os.path.join(ROOT, "data", "client", "data.grf"))
    ap.add_argument("--all", action="store_true")
    a = ap.parse_args()
    atlas = os.path.join(a.client, "lib", "game", "src", "world_atlas", "atlas.txt")
    placed, off, entrance, alias, dests, links = {}, {}, {}, {}, set(), {}
    for line in open(atlas, encoding="utf-8"):
        f = line.split()
        if not f or f[0].startswith("#"):
            continue
        k = f[0].split("@")[0]
        if k == "M":
            placed[f[1]] = f[6]
        elif k == "Z":
            off[f[1]] = f[4]
        elif k == "E":
            entrance[f[1]] = f[2]
        elif k == "A":
            alias[f[1]] = f[2]
        elif k == "W":
            dests.add(f[4])
            links.setdefault(f[1], set()).add(f[4])
            links.setdefault(f[4], set()).add(f[1])
    warper = os.path.join(ROOT, "ios", "server-data", "npc", "custom", "playro", "warp_destinations.txt")
    if os.path.exists(warper):
        for m in re.finditer(r'F_PRW_Add",\s*\d+,\s*"[^"]*",\s*"([^"]+)"', open(warper, encoding="utf-8").read()):
            dests.add(m.group(1).lower())
    stand = sorted((dests | set(placed)) - {""})
    bad, rows = 0, []
    for m in stand:
        base = alias.get(m, m)
        if base in placed:
            continue
        if m in alias:
            if off.get(base) in ("F", "T"):
                rows.append(("ALIAS", m, f"era copy of {base}, which is off the atlas"))
                bad += 1
            continue
        kind = off.get(m)
        if kind is None:
            continue  # not a map the client knows (no gat): nothing to draw
        way = entrance.get(m)
        if kind in ("F", "T"):
            near = sorted(n for n in links.get(m, ()) if placed.get(n) in ("F", "T"))
            if near:
                where = f"shown at its way in on {way} (dark until {way} is visited)" if way else "not drawn"
                rows.append(("GAP", m, f"outdoor ({kind}) off the atlas beside {','.join(near)}; {where}"))
                bad += 1
            elif a.all:
                rows.append(("ISLAND", m, f"outdoor ({kind}) off the atlas, warps only to {','.join(sorted(links.get(m, ()))) or 'nothing'}"))
        elif not way and a.all:
            rows.append(("NOWAY", m, f"kind {kind} off the atlas with no way in"))
    if os.path.exists(a.grf):
        spec = importlib.util.spec_from_file_location("world_atlas", os.path.join(a.client, "tools", "gen", "world_atlas.py"))
        wa = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(wa)
        grf = wa.Grf(a.grf)
        extra = os.path.join(ROOT, "data", "era-maps")
        for m in sorted(placed):
            n = wa.MINIMAP.format(m)
            if not os.path.exists(os.path.join(extra, n)) and not grf.has(n):
                rows.append(("NOTILE", m, "no minimap image"))
                bad += 1
    else:
        print(f"no {a.grf}: minimap images not checked", file=sys.stderr)
    for r in rows:
        print("%-6s %-16s %s" % r)
    print(f"{len(stand)} maps you can stand on, {len(placed)} on the atlas; {bad} reveal gaps", file=sys.stderr)
    return 1 if bad else 0


if __name__ == "__main__":
    sys.exit(main())
