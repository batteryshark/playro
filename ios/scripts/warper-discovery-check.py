#!/usr/bin/env python3
"""PlayRO wm (d57l): "New area discovered" against the warper. Playtest: discovering a field adds it to the warper.

The client toasts "New area discovered" (client/src/journal.rs) the first time the character enters a town, field or
dungeon the world map has not lit (world_atlas kind T/F/D; an era copy counts as its base map). The warper
(npc/custom/playro/warper.txt) unlocks a destination (warp_destinations.txt) when the character enters it (its map
event), enters one of its aliases (warper.txt's .@alias$ list), or the Journal has it (F_PRW_FromJournal).

For every map you can stand on (a warp's destination, any mod, a warper destination, or an atlas map) this reports:
  NOWARP   a town or field the client calls discovered that no warper row unlocks (error)
  ALIAS    an era copy the world map draws at a base map that is a warper destination, missing from the warper's
           alias list (entering it lights the base, but the warper would not unlock it) (error)
  DUNGEON  (informational) a dungeon the client calls discovered with no warper row (an instance never toasts)
  ROOM     (informational) a warper destination the client never toasts (an interior or other kind), with the map
           that unlocks it if aliased
Usage: warper-discovery-check.py [--client CHECKOUT] [--all]   (--all prints DUNGEON and ROOM rows)
Exit 1 on a NOWARP or ALIAS."""
import argparse
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
PLAYRO = os.path.join(ROOT, "ios", "server-data", "npc", "custom", "playro")


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--client", default=os.path.join(ROOT, "client"))
    ap.add_argument("--all", action="store_true")
    a = ap.parse_args()
    kind, alias, placed, reach = {}, {}, set(), set()
    for line in open(os.path.join(a.client, "lib", "game", "src", "world_atlas", "atlas.txt"), encoding="utf-8"):
        f = line.split()
        if not f or f[0].startswith("#"):
            continue
        k = f[0].split("@")[0]
        if k == "M":
            kind[f[1]] = f[6]
            placed.add(f[1])
        elif k == "Z":
            kind[f[1]] = f[4]
        elif k == "A":
            alias[f[1]] = f[2]
        elif k == "W":
            reach.add(f[4])
    dest = {}
    text = open(os.path.join(PLAYRO, "warp_destinations.txt"), encoding="utf-8").read()
    for m in re.finditer(r'F_PRW_Add",\s*(\d+),\s*"[^"]*",\s*"([^"]+)",\s*"([^"]+)"', text):
        dest[m.group(2).lower()] = m.group(3)
    warper = open(os.path.join(PLAYRO, "warper.txt"), encoding="utf-8").read()
    block = re.search(r"setarray \.@alias\$,(.*?);", warper, re.S).group(1)
    names = re.findall(r'"([^"]+)"', block)
    walias = dict(zip(names[0::2], names[1::2]))

    def toast_kind(m):
        return kind.get(m) or kind.get(alias.get(m, m)) or "O"

    def unlocks(m):
        """the warper row entering m unlocks, if any"""
        if m in dest:
            return m
        if walias.get(m) in dest:
            return walias[m]
        return None

    rows = {"NOWARP": [], "ALIAS": [], "DUNGEON": [], "ROOM": []}
    for m in sorted(reach | set(dest) | placed):
        k = toast_kind(m)
        if "@" in m:
            continue  # an instance: the client does not toast it
        if k in ("T", "F", "D"):
            if unlocks(m):
                continue
            base = alias.get(m)
            if base and base in dest:
                rows["ALIAS"].append(f"ALIAS   {m:14s} drawn at {base} ({dest[base]}), not in warper.txt's alias list")
            elif k == "D":
                rows["DUNGEON"].append(f"DUNGEON {m:14s} discovered, no warper row")
            else:
                rows["NOWARP"].append(f"NOWARP  {m:14s} {'town' if k == 'T' else 'field'} discovered (kind {k}{', atlas' if m in placed else ''}), no warper row unlocks it")
    for m in sorted(dest):
        if toast_kind(m) not in ("T", "F", "D"):
            by = sorted(x for x, b in walias.items() if b == m)
            rows["ROOM"].append(f"ROOM    {m:14s} {dest[m]}: no toast of its own" + (f"; unlocked by {', '.join(by)}" if by else ""))
    n = len(rows["NOWARP"]) + len(rows["ALIAS"])
    for key in ("NOWARP", "ALIAS", "DUNGEON", "ROOM"):
        print(f"{key}: {len(rows[key])}")
        if key in ("NOWARP", "ALIAS") or a.all:
            for r in rows[key]:
                print("  " + r)
    print(f"{len(dest)} warper destinations, {len(walias)} aliases; {n} problems")
    sys.exit(1 if n else 0)


if __name__ == "__main__":
    main()
