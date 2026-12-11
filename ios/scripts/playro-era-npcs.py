#!/usr/bin/env python3
"""PlayRO d50: the era towns' NPCs (npc/custom/playro/era_towns_npcs.txt), made from the NPCs our renewal server
loads on the town they stand in for: every visible NPC and shop as a duplicate() at the same cell (Christmas towns,
Classic Alberta: drawn on the same frame) or at the old town's cell (Classic Izlude: the cell rAthena's Jan 2009
scripts gave it, else shifted 32 rows down), moved to the nearest walkable cell when the old map has none there;
the warps (Christmas towns: today's, at the same cells; the classic towns' warps are written by hand in
era_towns.txt) and the mapflags. NPCs that hide themselves at start (quest scenes) and invisible ones without a touch
area are left out; so is anything whose cell, and every cell around it, is closed on the old map.
Prints what it left out or moved (CURRENT.md lists them per era).

Read only on its inputs. Usage (from the project root):
  python3 -I ios/scripts/playro-era-npcs.py > ios/server-data/npc/custom/playro/era_towns_npcs.txt
"""
import os
import re
import struct
import sys
import zlib

PROJECT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SERVER = os.path.join(PROJECT, "server")
EXTRA = os.path.join(PROJECT, "ios/server-data/npc/custom")
EXTRA_DATA = os.path.join(PROJECT, "data/era-maps/data")

# the old Alberta (Classic, Christmas): the ship crews whose piers are not on it, on the old east piers
ALBERTA_OLD = {"Aibakthing_ayothaya": (247, 43), "Crewman_bra2": (246, 90), "Dewata Sailor#alberta": (248, 93),
               "Optamara Crew#alberta": (242, 92)}

# target map, source map, row shift, positions by unique name (Classic Izlude: rAthena's Jan 2009 npc/ scripts),
# names left out, warps copied
ERAS = [
    ("prt_xmas", "prontera", 0, {}, set(), True),
    ("prt_chxmas", "prt_church", 0, {}, set(), True),
    ("gef_xmas", "geffen", 0, {}, set(), True),
    ("alde_xmas", "aldebaran", 0, {}, set(), True),
    ("alb_xmas", "alberta", 0, ALBERTA_OLD, set(), True),
    ("alberta_old", "alberta", 0, ALBERTA_OLD, set(), True),
    ("izlude_old", "izlude", -32, {
        # rAthena 21b7ebe (15 Jan 2009) npc/cities/izlude.txt and friends: the old town's cells
        "Sailor_izlude": (201, 181), "Bonne_izlude": (55, 74), "Charfri_izlude": (135, 78),
        "Cuskoal_izlude": (119, 121), "Dega_izlude": (150, 118), "Kylick_izlude": (150, 143),
        "Red_izlude": (56, 126), "Cebalis_izlude": (58, 126), "Soldier_izlude": (124, 178),
        "Honeymoon_Helper_Izlude": (171, 185), "kaf_izlude": (134, 87), "Edgar_izlude": (182, 186),
        "Scamp": (186, 57), "Airship_Staff_izlude": (201, 54), "MailBox": (136, 94),
        "Butcher#iz": (105, 99), "Fruit Gardener#iz": (94, 98), "Vendor from Milk Ranch#i": (105, 92),
        "Guide#01izlude": (121, 87), "SmileHelper": (129, 118), "BulletinBoard_iz": (131, 116),
        "MercMerchant": (56, 139), "Mercenary_Switch": (47, 139),
    }, {
        # the novice academy and the Izlude copies' channel (not on the old map), Criatura's signboards
        "Channel Warp Official", "Criatura Academy Staff#0", "Information Staff#0", "Instructor Argos#iz",
        "Academy Student#0", "Cultivated Red Plant#0", "Captain Carocc#iz", "Airship#iz", "Arena#iz",
        "Bulletin Board#iz", "Talkative Kid#iz", "Talkative Adventurer#iz",
        # Help Me Shorty: its scene is drawn around today's harbour
        "Black Shadow#fgtg01", "Mysterious Creature#fgtg01", "#fgtg01", "#fgtg02", "#fgtg03", "Shorty#fgtg01",
    }, False),
]

HIDDEN = {"-1", "HIDDEN_NPC", "HIDDEN_WARP_NPC", "111", "139", "844", "WARPNPC", "45", "CLEAR_NPC", "1_SHADOW_NPC"}
HEAD = re.compile(r"^([A-Za-z0-9_@-]+)(?:,(\d+),(\d+)(?:,(\d+))?)?\t(script|shop|cashshop|itemshop|pointshop|marketshop|"
                  r"trader|duplicate\([^)]*\)|warp2?|mapflag|script\(CLOAKED\)|monster|boss_monster)\t([^\t]*)(?:\t(.*))?$")
FUNC = re.compile(r"^function\tscript\t")


def conf_files():
    seen, files = set(), []

    def follow(conf):
        p = os.path.join(SERVER, conf)
        if not os.path.exists(p) or p in seen:
            return
        seen.add(p)
        for line in uncomment(open(p, errors="replace").read()).split("\n"):
            line = line.split("//")[0].strip()
            m = re.match(r"(npc|import):\s*(\S+)", line)
            if m:
                (files.append(os.path.join(SERVER, m.group(2))) if m.group(1) == "npc" else follow(m.group(2)))
    follow("npc/re/scripts_main.conf")
    follow("npc/scripts_custom.conf")
    for f in sorted(os.listdir(os.path.join(EXTRA, "nostalre-ios"))):
        files.append(os.path.join(EXTRA, "nostalre-ios", f))
    for f in sorted(os.listdir(os.path.join(EXTRA, "playro"))):
        if f.startswith("era_towns") or f.startswith("satan_morroc"):
            continue
        files.append(os.path.join(EXTRA, "playro", f))
    return [f for f in files if os.path.exists(f) and f.endswith(".txt")]


def uncomment(text):
    """/* ... */ blocks blanked out (their newlines kept, so line numbers stay)"""
    return re.sub(r"/\*.*?\*/", lambda m: "\n" * m.group(0).count("\n"), text, flags=re.S)


def read_npcs(files):
    """(npc headers on any map, bodies by unique name)"""
    npcs, bodies = [], {}
    for f in files:
        lines = uncomment(open(f, errors="replace").read()).split("\n")
        cur = None
        for i, line in enumerate(lines):
            m = HEAD.match(line.rstrip("\r"))
            if m or FUNC.match(line):
                cur = None
            if not m:
                if cur is not None:
                    bodies[cur].append(line)
                continue
            mp, x, y, d, kind, name, rest = m.groups()
            rest = (rest or "").split("//")[0].rstrip()
            uniq = name.split("::", 1)[1] if "::" in name else name
            if kind.startswith("script"):
                cur = uniq
                bodies[cur] = [rest]
            npcs.append(dict(map=mp, x=int(x or 0), y=int(y or 0), dir=d or "0", kind=kind, name=name, rest=rest,
                             uniq=uniq, file=os.path.relpath(f, PROJECT), line=i + 1))
    return npcs, {k: "\n".join(v) for k, v in bodies.items()}


def gat_cells(path):
    g = open(path, "rb").read()
    w, h = struct.unpack_from("<ii", g, 6)
    t = [struct.unpack_from("<I", g, 14 + i * 20 + 16)[0] & 0xFF for i in range(w * h)]
    return w, h, t


def walkable(c, x, y):
    w, h, t = c
    return 0 < x < w - 1 and 0 < y < h - 1 and t[x + y * w] not in (1, 5)


def nearest(c, x, y, taken, radius):
    best = None
    for r in range(radius + 1):
        for yy in range(y - r, y + r + 1):
            for xx in range(x - r, x + r + 1):
                if max(abs(xx - x), abs(yy - y)) != r or (xx, yy) in taken or not walkable(c, xx, yy):
                    continue
                d = (xx - x) ** 2 + (yy - y) ** 2
                if best is None or d < best[0]:
                    best = (d, xx, yy)
        if best:
            return best[1], best[2]
    return None


SELF_HIDE = r"(disablenpc|hideonnpc|cloakonnpc)\s*\(?\s*(strnpcinfo\s*\(\s*0\s*\)|\"%s\")"


def main():
    npcs, bodies = read_npcs(conf_files())
    out, report = [], []
    out.append("//===== PlayRO ================================================================")
    out.append("//= d50 era towns' NPCs: GENERATED by ios/scripts/playro-era-npcs.py from the NPCs our")
    out.append("//= renewal server loads on today's towns (do not edit by hand: change the generator).")
    out.append("//= Each is a duplicate() of today's NPC (the same script, its own name), its warps and")
    out.append("//= mapflags; the era's own warps, Kafra and time-rift pair are in era_towns.txt.")
    out.append("//==============================================================================")
    n = 0
    for dst, src, shift, pos, skip, warps in ERAS:
        cells = gat_cells(os.path.join(EXTRA_DATA, dst + ".gat"))
        out.append("")
        out.append(f"// {dst} (from {src}) " + "-" * (100 - len(dst) - len(src)))
        taken = set()
        kept = moved = 0
        for npc in npcs:
            if npc["map"] != src:
                continue
            kind, name, rest = npc["kind"], npc["name"], npc["rest"]
            disp = name.split("::")[0]
            if kind == "mapflag":
                out.append(f"{dst}\tmapflag\t{name}" + (f"\t{rest}" if rest else ""))
                continue
            if kind in ("monster", "boss_monster"):
                continue
            if kind.startswith("warp"):
                if not warps:
                    continue
                span, dmap, dx, dy = re.match(r"(\d+,\d+),([^,]+),(\d+),(\d+)", rest).groups()
                if dmap == src:
                    dmap = dst
                x, y = npc["x"], npc["y"] + shift
                if not walkable(cells, x, y):
                    near = nearest(cells, x, y, set(), 2)
                    if not near:
                        report.append(f"{dst}: warp {name} {npc['x']},{npc['y']} -> {rest}: closed on the old map, left out")
                        continue
                n += 1
                out.append(f"{dst},{x},{y},0\twarp\tera_w{n}\t{span},{dmap},{dx},{dy}")
                continue
            if name in skip or disp in skip:
                report.append(f"{dst}: {disp} left out (not in this era)")
                continue
            if kind == "script(CLOAKED)":
                report.append(f"{dst}: {disp} left out (cloaked quest NPC)")
                continue
            if kind.startswith("duplicate("):
                source = kind[len("duplicate("):-1]
            else:
                source = npc["uniq"]
            parts = rest.split(",")
            sprite = parts[0].strip().rstrip("{").strip()
            area = ""
            if kind.startswith("script") or kind.startswith("duplicate"):
                if len(parts) >= 3 and parts[1].strip().isdigit() and parts[2].strip().rstrip("{").strip().isdigit():
                    area = f",{parts[1].strip()},{parts[2].strip().rstrip('{').strip()}"
            if sprite in HIDDEN and not area:
                continue
            body = bodies.get(source, "")
            if "OnInit" in body and re.search(SELF_HIDE % re.escape(source), body):
                report.append(f"{dst}: {disp} left out (hides itself: a quest scene)")
                continue
            x, y = pos.get(disp, pos.get(source, (npc["x"], npc["y"] + shift)))
            spot = nearest(cells, x, y, taken, 4)
            if not spot:
                report.append(f"{dst}: {disp} ({npc['file']}:{npc['line']}) left out: {npc['x']},{npc['y']} is closed on the old map")
                continue
            if spot != (x, y):
                moved += 1
                report.append(f"{dst}: {disp} moved {x},{y} -> {spot[0]},{spot[1]}")
            taken.add(spot)
            kept += 1
            n += 1
            out.append(f"{dst},{spot[0]},{spot[1]},{npc['dir']}\tduplicate({source})\t{disp}::era_n{n}\t{sprite}{area}")
        report.append(f"{dst}: {kept} NPCs ({moved} moved)")
    print("\n".join(out))
    sys.stderr.write("\n".join(report) + "\n")


if __name__ == "__main__":
    main()
