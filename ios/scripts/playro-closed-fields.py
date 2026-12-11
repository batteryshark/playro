#!/usr/bin/env python3
"""PlayRO wx: generates ios/server-data/npc/custom/playro/closed_fields.txt, the links Renewal rAthena closed between
fields the server still loads, put back where the client still draws them.

Renewal rAthena comments out some field warps (npc/re/warps/fields/*.txt, "Disabled on Renewal" in
npc/re/mobs/fields/*.txt): Zenhai Marsh's east exit and Fortress Saint Darmain (West)'s north exit to Border of
Papuchica Forest (cmd_fild05), the Geffen, Hugel, Einbroch, Juno, Rachel and Veins fields' closed links. The maps still
load (conf/maps_athena.conf, the map cache) and the client still paints the exits on their minimaps, so a player sees
an exit that does nothing. d47 put Payon Forest 5 and 11 back by hand (payon_fields.txt); this does the rest the same
way:

  warps    every commented-out warp line of npc/re/warps whose two maps the server loads, whose map pair has no loaded
           warp, and that a painted exit dot marks (ios/scripts/warp-exits-check.py's reading of the minimap) at
           either end: the line as rAthena has it, both directions
  monsters a map those warps open that has no loaded monster line gets its pre-renewal ones
           (npc/pre-re/mobs/fields/*.txt), less a boss Renewal already spawns elsewhere

sd: the Sograt Desert fields Renewal does not load at all (moc_fild04-06/08-10/14/15, REOPENED: Episode 12.1 took
them out; db/map_cache.dat and db/map_index.txt still have them, the client has their files) are loaded again by
ios/server-data/map_conf.append.txt, so the rules above take them in: their warps both ways where a dot is painted,
their monsters from the commented-out pre-renewal lines (npc/pre-re/mobs/fields/morocc.txt, "Disabled on Episode
12.1"), and one way into a town (TOWN: Sograt Desert 10's west exit into Morroc, arriving off Morroc's own east gate,
which Renewal sends to the Ruined Morroc era's moc_fild20 and keeps). See docs/modern/sd.md.

  ios/scripts/playro-closed-fields.py            writes the file
  ios/scripts/playro-closed-fields.py --check    fails if the file is out of date
Registered in ios/server-data/scripts_custom.append.txt."""
import importlib.util
import os
import re
import sys
from collections import defaultdict

P = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
OUT = os.path.join(P, "ios/server-data/npc/custom/playro/closed_fields.txt")
SERVER = os.path.join(P, "server")
CHECK = os.path.join(P, "ios/scripts/warp-exits-check.py")
# fields only (a guild castle's or a town's closed door is not this), and not the Ruined Morroc era's fields
# (moc_fild20-22: Server Settings > Era, ruined_morocc.txt)
FIELD = re.compile(r"^[a-z]+_fild\d+$")
ERA = re.compile(r"^moc_fild2\d$")
# sd: maps Renewal does not load, loaded again (map_conf.append.txt; --check fails if it does not list them)
REOPENED = ("moc_fild04", "moc_fild05", "moc_fild06", "moc_fild08", "moc_fild09", "moc_fild10", "moc_fild14",
            "moc_fild15")
WARP_AREA = re.compile(r"^[^,]+,(\d+),(\d+),\d+\t+warp\t+[^\t]+\t+(\d+),(\d+),")
MAP_CONF = os.path.join(P, "ios/server-data/map_conf.append.txt")
# sd: a reopened field's painted exit into a town, one way (the town's own gate stays as Renewal has it), and the
# cell it arrives at: rAthena's line lands on Morroc's east gate (299,207, Renewal's warp to moc_fild20), so one
# step west of it, the Ruined Morroc era's anchor for that gate (era_keeper.txt: 296,207)
TOWN = {("moc_fild10", "morocc"): (296, 207)}
MOB = re.compile(r"^([A-Za-z0-9_@.\-]+),\d+,\d+(?:,\d+,\d+)?\t+(monster|boss_monster)\t+[^\t]+\t+(\d+),")


def check_module():
    spec = importlib.util.spec_from_file_location("warp_exits_check", CHECK)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def main():
    conf = open(MAP_CONF, encoding="latin-1").read()
    missing = [m for m in REOPENED if not re.search(rf"^map:\s*{m}\s*$", conf, re.M)]
    if missing:
        sys.exit(f"{MAP_CONF} does not load {', '.join(missing)}")
    wc = check_module()
    client = os.environ.get("PLAYRO_CLIENT", os.path.join(P, "client"))
    wa = wc.load_atlas_module(client)
    files = [f for f in wa.resolve_scripts(SERVER, os.path.join(P, "ios/server-data"))
             if os.path.realpath(f) != os.path.realpath(OUT)]
    loaded_warps = wc.load_warps(files)
    pairs = {(w[0], w[5]) for w in loaded_warps}
    maps = wc.loaded_maps()
    cache = wc.map_caches()
    grf = wa.Grf(os.path.join(P, "data/client/data.grf"))

    # the closed warps (rAthena's lines, in file order)
    closed = []
    towns = []
    for d, _, names in sorted(os.walk(os.path.join(SERVER, "npc/re/warps"))):
        for n in sorted(names):
            path = os.path.join(d, n)
            for line in open(path, encoding="latin-1").read().splitlines():
                if not line.lstrip().startswith("//"):
                    continue
                text = re.sub(r"^\s*//\s*", "", line)
                m = wc.WARP.match(text)
                if not m:
                    continue
                mp, x, y, xs, ys, dest, dx, dy = m.groups()
                mp, dest = mp.lower(), dest.lower()
                if (mp, dest) in TOWN:
                    towns.append((os.path.relpath(path, SERVER), text.split("//")[0].rstrip(), mp, int(x), int(y), dest))
                    continue
                if not all(FIELD.match(m) and not ERA.match(m) for m in (mp, dest)):
                    continue
                if mp in maps and dest in maps and mp in cache and dest in cache and (mp, dest) not in pairs:
                    closed.append((os.path.relpath(path, SERVER), text.split("//")[0].rstrip(), mp, int(x), int(y), dest))

    # the painted dots of the maps involved
    dots = {}
    for mp in sorted({c[2] for c in closed} | {c[2] for c in towns}):
        name = wc.MINIMAP.format(mp)
        if grf.has(name):
            w, h = cache[mp][0], cache[mp][1]
            dots[mp] = (w, h, wc.dots(grf.read(name), w, h))

    def marked(mp, x, y):
        if mp not in dots:
            return False
        w, h, ds = dots[mp]
        for dx, dy in ds:
            r = wc.EDGE_NEAR if min(dx, dy, w - 1 - dx, h - 1 - dy) <= wc.EDGE else wc.NEAR
            if abs(dx - x) <= r and abs(dy - y) <= r:
                return True
        return False

    # a line whose cell Renewal gave another warp is replaced, not closed (ein_fild01 106,34 and 234,34: Renewal's
    # Einbroch Field 1 goes to Field 5 there, Field 2 is gone from its cells)
    taken = defaultdict(list)
    for w in loaded_warps:
        taken[w[0]].append((w[1], w[2]))
    closed = [c for c in closed if not any(abs(x - c[3]) <= 3 and abs(y - c[4]) <= 3 for x, y in taken[c[2]])]
    # and the arrival a cell you can stand on (or next to one): ein_fild02's second way to ein_fild01 lands in
    # Renewal's walls
    grids = {}

    def lands(c):
        if c[5] not in grids:
            grids[c[5]] = wc.Cells(cache[c[5]])
        return grids[c[5]].near_area(*map(int, c[1].split(",")[-2:]), 2) >= 0
    closed = [c for c in closed if lands(c)]
    pick = {(c[2], c[5]) for c in closed if marked(c[2], c[3], c[4])}
    pick |= {(b, a) for a, b in pick if any((c[2], c[5]) == (b, a) for c in closed)}
    # both ways (the way back restored too, or loaded) or not at all
    pick = {(a, b) for a, b in pick if (b, a) in pick or (b, a) in pairs}
    # and a painted way out of a field that is open (a loaded warp or a link above leads in), one way: Einbroch
    # Field 2's exits to Field 1 and 5 (Renewal's Field 1 has no cell back), Veins Field 5's to Field 6 (pre-renewal's
    # way back is Field 6's two-way script, Renewal's sends you to Field 4 only)
    opened = {w[5] for w in loaded_warps} | {b for a, b in pick}
    pick |= {(c[2], c[5]) for c in closed if c[2] in opened and marked(c[2], c[3], c[4])}
    chosen = [c for c in closed if (c[2], c[5]) in pick]
    # a reopened field's painted way into a town, one way, arriving at TOWN's cell
    for f, text, mp, x, y, dest in towns:
        if mp in opened and marked(mp, x, y) and (mp, dest) not in pairs:
            tx, ty = TOWN[(mp, dest)]
            chosen.append((f, re.sub(r",\d+,\d+$", f",{tx},{ty}", text), mp, x, y, dest))

    # sd: an arrival inside a warp's touch area on the map it lands on would send the player on at once (rAthena
    # touches the cell you load in on): moved to the nearest cell you can stand on, in the same walk area, clear of
    # every warp there. Sograt Desert 15's west exit lands at 376,197 of Desert 11, inside Renewal's east gate to
    # moc_fild20 (377,197, 2x6), which Renewal kept where the pre-renewal line had its gate to Desert 15 (379,197)
    areas = defaultdict(list)
    for w in loaded_warps:
        areas[w[0]].append((w[1], w[2], w[3], w[4]))
    for c in chosen:
        g = WARP_AREA.match(c[1])
        areas[c[2]].append(tuple(map(int, g.group(1, 2, 3, 4))))

    def clear(mp, x, y):
        return all(abs(x - ax) > xs or abs(y - ay) > ys for ax, ay, xs, ys in areas[mp])

    def place(c):
        tx, ty = map(int, c[1].split(",")[-2:])
        if clear(c[5], tx, ty):
            return c
        if c[5] not in grids:
            grids[c[5]] = wc.Cells(cache[c[5]])
        g = grids[c[5]]
        want = g.near_area(tx, ty, 2)
        for d in range(1, 12):
            for dy in range(-d, d + 1):
                for dx in range(-d, d + 1):
                    x, y = tx + dx, ty + dy
                    if max(abs(dx), abs(dy)) == d and g.at(x, y) == want and clear(c[5], x, y):
                        return (c[0], re.sub(r",\d+,\d+$", f",{x},{y}", c[1]) + f"\t// PlayRO: {tx},{ty} is on a warp",
                                *c[2:])
        sys.exit(f"no clear arrival for {c[1]}")
    chosen = [place(c) for c in chosen]

    # monsters: maps the warps open with no loaded monster line
    spawned = defaultdict(int)
    bosses = set()
    for f in files:
        for line in open(f, encoding="latin-1").read().splitlines():
            m = MOB.match(line)
            if m:
                spawned[m.group(1).lower()] += 1
                if m.group(2) == "boss_monster":
                    bosses.add(int(m.group(3)))
    # only for a field these warps open (no loaded warp led in): one Renewal reaches and keeps empty (Einbroch
    # Field 1, Veins Field 6) stays as Renewal has it
    reached = {w[5] for w in loaded_warps}
    empty = sorted({c[5] for c in chosen} - reached)
    empty = [mp for mp in empty if spawned[mp] == 0]
    mobs = defaultdict(list)
    pre = os.path.join(SERVER, "npc/pre-re/mobs/fields")
    for n in sorted(os.listdir(pre)):
        for line in open(os.path.join(pre, n), encoding="latin-1").read().splitlines():
            m = MOB.match(line)
            if not m and line.startswith("//"):
                # a reopened field's lines are commented out ("Disabled on Episode 12.1")
                m = MOB.match(line[2:])
                line = line[2:] if m and m.group(1).lower() in REOPENED else line
                m = m if m and m.group(1).lower() in REOPENED else None
            if m and m.group(1).lower() in empty:
                # a boss Renewal spawns elsewhere, even as a plain monster line (Phreeoni: Sograt Desert 15 before
                # Episode 12.1, Desert 17 now)
                if int(m.group(3)) in bosses:
                    continue
                mobs[m.group(1).lower()].append((f"npc/pre-re/mobs/fields/{n}", line.rstrip()))

    out = ["//===== PlayRO ================================================================",
           "//= Fields Renewal closed, opened again (wx, sd). GENERATED by ios/scripts/playro-closed-fields.py from",
           "//= rAthena's own lines; do not edit. Renewal rAthena comments these warps out and leaves some of the",
           "//= fields without monsters, but the server still loads the maps and the client still paints the exits",
           "//= on their minimaps (Fortress Saint Darmain (West)'s north exit, Zenhai Marsh's east exit...).",
           "//= sd: the Sograt Desert fields Episode 12.1 took out (moc_fild04-06/08-10/14/15), loaded again by",
           "//= map_conf.append.txt: their warps and their pre-renewal monsters.",
           "//= Payon Forest 5 and 11: payon_fields.txt (d47).",
           "//==============================================================================",
           "",
           "// warps (npc/re/warps lines, commented out there)"]
    src = None
    for f, text, *_ in chosen:
        if f != src:
            out.append(f"// {f}")
            src = f
        out.append(text)
    for mp in empty:
        out.append("")
        if mobs[mp]:
            out.append(f"// {mp}: pre-renewal monsters ({mobs[mp][0][0]})")
            out += [line for _, line in mobs[mp]]
        else:
            out.append(f"// {mp}: no pre-renewal monster lines either")
    # sr: the mod registers itself with server_rules.txt (the client's capability handshake)
    out += ["", "// sr: registers with server_rules.txt (the client's capability handshake; docs/SERVER-MODS.md's ids)",
            "-\tscript\tPRS_Mod_closed\t-1,{", "\tend;", "OnInit:", '\tcallfunc "F_PRS_Mod", "closed-fields", 1;',
            '\tcallfunc "F_PRS_Switch", "closed_fields", "World", "Fields Renewal closed, opened again (their warps)", '
            '"npc/custom/playro/closed_fields.txt";', "\tend;", "}"]
    text = "\n".join(out) + "\n"
    summary = (f"{len(chosen)} warps between {len({c[2] for c in chosen} | {c[5] for c in chosen})} maps; monsters "
               f"for {sum(1 for m in empty if mobs[m])} empty maps ({', '.join(empty) or 'none'})")
    if "--check" in sys.argv:
        if not os.path.exists(OUT) or open(OUT, encoding="latin-1").read() != text:
            sys.exit(f"{OUT} is out of date: run {sys.argv[0]}")
        print(f"{OUT}: up to date ({summary})")
        return
    open(OUT, "w", encoding="latin-1").write(text)
    print(f"{OUT}: {summary}")


if __name__ == "__main__":
    main()
