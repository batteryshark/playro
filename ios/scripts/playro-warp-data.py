#!/usr/bin/env python3
"""Generates ios/server-data/npc/custom/playro/warp_destinations.txt (PlayRO d42) from the destinations of rAthena's
stock warper (server/npc/custom/warper.txt: its Towns, Fields and Dungeons menus, names and cells, the
Renewal branch of its switches), so the unlock warper lists the same places at the same cells.

  ios/scripts/playro-warp-data.py            writes the file
  ios/scripts/playro-warp-data.py --check    fails if the file is out of date

Each destination becomes one line of F_PlayRO_WarpData:
    callfunc "F_PRW_Add", <category 0 town/1 field/2 dungeon>, "<group>", "<map>", "<name>", <x>, <y>, "<full name>";
Maps the server doesn't load are skipped at run time (F_PRW_Add).
d56a: the warper lists one flat A-Z list, so a map listed under two groups is kept once (the first) and a name two
places share ("Culvert 1" in Prontera's Culvert and in Glast Heim) gets its group in front ("Prontera Culvert 1",
"Glast Heim Culvert 1"; PREFIX names a group whose own name would repeat the place's).
wg: fields and dungeons are listed by group (Glast Heim > its floors), so a floor's name can be short ("Castle 1");
its full name, for the lists that mix groups (Recent, Favourites, a group with one floor open), puts the group in
front when the name does not already say it ("Glast Heim - Castle 1"; "Clock Tower 2" stays)."""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(ROOT, "server/npc/custom/warper.txt")
OUT = os.path.join(ROOT, "ios/server-data/npc/custom/playro/warp_destinations.txt")
# d56a: what goes in front of a shared name, when not the group's own name
PREFIX = {"Culvert": "Prontera"}
# wm (d57l): places the world map lights as a town, field or dungeon that the stock warper does not list, so
# discovering one adds it to the warper too (ios/scripts/warper-discovery-check.py): (category, group, map, name,
# x, y), each placed after its group's last row. The cells are where the stock Warper duplicates stand (moc_ruins,
# pay_arche, izlu2dun, alb2trea) or walkable cells by the town's way in (ra_temple)
EXTRA = [
    (0, "Towns", "moc_ruins", "Morroc Ruins", 60, 161),
    (0, "Towns", "ra_temple", "Freya's Grand Temple", 119, 137),
    (1, "Payon Forests", "pay_arche", "Archer Village", 39, 131),
    (2, "Byalan Dungeon", "izlu2dun", "Byalan Island", 108, 88),
    (2, "Sunken Ship", "alb2trea", "Sunken Ship Island", 62, 69),
]


def unique_names(rows):
    """d56a: each map once (the first group that lists it); shared names prefixed with their group."""
    seen, kept = set(), []
    for r in rows:
        if (r[0], r[2]) in seen:
            continue
        seen.add((r[0], r[2]))
        kept.append(r)
    count = {}
    for r in kept:
        count[r[3]] = count.get(r[3], 0) + 1
    out = []
    for cat, group, mp, name, x, y in kept:
        if count[name] > 1:
            pre = PREFIX.get(group, group)
            if not name.startswith(pre):
                name = f"{pre} {name}"
        out.append((cat, group, mp, name, x, y))
    names = [r[3] for r in out]
    dup = sorted({n for n in names if names.count(n) > 1})
    if dup:
        sys.exit(f"names still shared: {dup}")
    return out


def full_names(rows):
    """wg: (row..., full name): the group in front of a field's or dungeon's name that does not name it already (the
    group's first word not in it), for groups of more than one place."""
    size = {}
    for r in rows:
        size[(r[0], r[1])] = size.get((r[0], r[1]), 0) + 1
    out = []
    for cat, group, mp, name, x, y in rows:
        full = name
        if cat != 0 and size[(cat, group)] > 1 and group.split(" ")[0] not in name:
            full = f"{group} - {name}"
        out.append((cat, group, mp, name, x, y, full))
    return out


def strings(s):
    return re.findall(r'"([^"]*)"', s)


def section(text, label, nxt):
    start = re.search(r"^\s*" + label + r":\s*$", text, re.M).end()
    end = re.search(r"^\s*" + nxt + r":\s*$", text, re.M).start() if nxt else len(text)
    return text[start:end]


def menu_pairs(block):
    """The first menu statement: [(name, label)]."""
    m = re.search(r"\bmenu\b(.*?);", block, re.S)
    return re.findall(r'"([^"]*)"\s*,\s*([A-Za-z]+\d+)', m.group(1))


def label_blocks(block, prefix):
    parts = re.split(r"^\s*(" + prefix + r"\d+):", block, flags=re.M)
    return {parts[i]: parts[i + 1] for i in range(1, len(parts), 2)}


def appended():
    """the maps ios/server-data/map_conf.append.txt loads"""
    text = open(os.path.join(ROOT, "ios/server-data/map_conf.append.txt")).read()
    return set(re.findall(r"^map:\s*(\S+)", text, re.M))


def parse_block(code, other=False):
    """[(map, name, x, y)] for one label's code. other: the else branch (F29's .Satan_Morocc = false)."""
    code = code.split("}else{")[1 if other else 0]  # F29: the default (.Satan_Morocc = true) branch
    go = re.search(r'Go\("([^"]+)",(\d+),(\d+)\)', code)
    pick = re.search(r"Pick\((.*?)\);", code)
    if go and not pick:
        return [(go.group(1), None, int(go.group(2)), int(go.group(3)))]
    c = re.search(r"setarray @c\[(\d+)\],([\d,\s]+);", code)
    start = int(c.group(1))
    coords = [int(v) for v in c.group(2).replace("\n", "").split(",") if v.strip()]
    disp = re.search(r"Disp\((.*?)\);", code).group(1)
    dstr = strings(disp)[0]
    # the numbers after the string (d47: not inside it: "Nightmare Clock Tower, 2nd Floor" made Clock Tower 1..2)
    dnums = re.findall(r",\s*(\d+)", re.sub(r'"[^"]*"', '""', disp))
    if dnums:
        a, b = int(dnums[0]), int(dnums[1])
        names = [f"{dstr} {n}" for n in range(a, b + 1)]
    else:
        names = dstr.split(":")
    pargs = pick.group(1)
    pstr = strings(pargs)
    prefix = pstr[0]
    pnum = re.search(r'^"[^"]*"\s*,\s*(\d+)\s*$', pargs.strip())
    off = int(pnum.group(1)) if pnum else 0
    out = []
    for s, name in enumerate(names, 1):
        if prefix == "":
            i = s
            mp = pstr[s]
        else:
            i = s - off
            mp = f"{prefix}{i:02d}"
        k = i * 2 - start
        out.append((mp, name, coords[k], coords[k + 1]))
    return out


def main():
    text = open(SRC).read()
    towns = section(text, "Towns", "Fields")
    fields = section(text, "Fields", "Dungeons")
    dungeons = section(text, "Dungeons", "Castles")
    rows = []
    tblocks = label_blocks(towns, "T")
    for name, lab in menu_pairs(towns):
        mp, _, x, y = parse_block(tblocks[lab])[0]
        rows.append((0, "Towns", mp, name, x, y))
    for cat, block, pfx in ((1, fields, "F"), (2, dungeons, "D")):
        blocks = label_blocks(block, pfx)
        for group, lab in menu_pairs(block):
            code = blocks[lab]
            if "SubD" in code:  # D23: a sub-menu, each entry its own group
                subs = label_blocks(block, "SubD")
                for sname, slab in menu_pairs(code):
                    for mp, n, x, y in parse_block(subs[slab]):
                        rows.append((cat, sname, mp, n or sname, x, y))
                continue
            got = parse_block(code)
            if "}else{" in code:
                # sd: the Sograt Desert fields Episode 12.1 took out (the else branch's moc_fild04-06/08-10/14/15),
                # which PlayRO loads again (map_conf.append.txt): listed with the others, in map order
                have = {r[0] for r in got}
                got = sorted(got + [r for r in parse_block(code, True) if r[0] not in have and r[0] in appended()],
                             key=lambda r: r[0])
            for mp, n, x, y in got:
                rows.append((cat, group, mp, n or group, x, y))
    for extra in EXTRA:
        last = max((i for i, r in enumerate(rows) if r[:2] == extra[:2]), default=len(rows) - 1)
        rows.insert(last + 1, extra)
    rows = full_names(unique_names(rows))
    lines = [
        "//===== PlayRO ================================================================",
        "//= Warp destinations for the unlock warper (warper.txt beside this file).",
        "//= GENERATED by ios/scripts/playro-warp-data.py from rAthena's stock",
        "//= npc/custom/warper.txt (Towns, Fields, Dungeons; Renewal) and its EXTRA places. Do not edit by hand.",
        "//= category: 0 town, 1 field, 2 dungeon. Maps the server lacks are skipped.",
        "//==============================================================================",
        "function\tscript\tF_PlayRO_WarpData\t{",
    ]
    for cat, group, mp, name, x, y, full in rows:
        lines.append(f'\tcallfunc "F_PRW_Add", {cat}, "{group}", "{mp}", "{name}", {x}, {y}, "{full}";')
    lines += ["\treturn;", "}", ""]
    out = "\n".join(lines)
    if "--check" in sys.argv:
        if open(OUT).read() != out:
            sys.exit(f"{OUT} is out of date: run {sys.argv[0]}")
        return
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    open(OUT, "w").write(out)
    print(f"{len(rows)} destinations -> {os.path.relpath(OUT, ROOT)}")


main()
