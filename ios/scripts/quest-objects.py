#!/usr/bin/env python3
"""PlayRO qh (d57o): the quest objects a player off their quest never sees.

Playtest: the props in the fields that do nothing when you are not on their quest (ein_fild09's Suspicious Heap of Earth,
the 4_SOIL / 4_TRACE / 4_POINT_* props, quest props that hide when tapped) should stay hidden until you are on the
quest. The achievement treasure chests stay: they are meant to be found.

Reads the npc scripts a packaged rAthena server loads (default build/app-sim/nostalRE.app/server, as nav-data.py) and
finds the NPCs whose click (the script's main body) first checks the quest log or a quest variable and, when that check
fails, ends at once: silently, or (a prop only) with a line of text and nothing else. Such an NPC is "hide-capable":
the server script npc/custom/playro/quest_objects.txt cloaks it for a player for whom that same check fails.

The condition is the NPC's own, copied verbatim (so "on the quest" means exactly what its script means), and only
when it is made of things the quest log or the character holds: checkquest / isbegin_quest / questprogress, a
character variable, numbers, comparisons, && || !. Anything else (an item count, the level, the job, a temporary
or NPC variable, a function) and the NPC is "unsure" and left alone.

Never hidden (conservative), whatever its first check says:
  - a person (a sprite that is a man, a woman or a monster; only props and invisible spots are objects);
  - an NPC with a walk-in trigger (OnTouch / OnTouch_: a per-player cloak stops it firing);
  - an NPC its own script hides at start (OnInit cloakonnpc / disablenpc / hideonnpc: the quest already shows it);
  - an achievement treasure chest (#tr<id>), a shop, a warp, a Kafra;
  - an NPC whose exit branch does anything but talk (mes / next / close / end / npctalk): it does something off
    the quest;
  - an NPC whose unique name is not unique (cloakonnpc finds NPCs by it).
Hand decisions: ios/scripts/quest-objects-hand.tsv (`exname<TAB>hide|keep<TAB>why`), applied after the parser and
listed as hand-checked in the output.

Writes ios/server-data/npc/custom/playro/quest_objects_data.txt (the table: per map, its objects; per object its
condition, its quest ids and whether its script hides it itself) and prints the counts.

Usage: python3 ios/scripts/quest-objects.py [SERVER_DIR] [--report FILE]
"""

import os
import re
import sys
import fnmatch
from collections import Counter, defaultdict

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
args = [a for i, a in enumerate(sys.argv[1:]) if not a.startswith("--") and sys.argv[i] != "--report"]
SERVER = args[0] if args else os.path.join(ROOT, "build", "app-sim", "nostalRE.app", "server")
REPORT = sys.argv[sys.argv.index("--report") + 1] if "--report" in sys.argv else None
OUT = os.path.join(ROOT, "ios", "server-data", "npc", "custom", "playro", "quest_objects_data.txt")
HAND = os.path.join(ROOT, "ios", "scripts", "quest-objects-hand.tsv")

# --- the npc files the map server loads, in order (as nav-data.py)

MAPS_LOADED = set()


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
            if arg not in out:
                out.append(arg)
        elif kind == "delnpc":
            out[:] = [f for f in out if f != arg]
        elif kind == "import":
            conf_files(arg, out, seen)
        elif kind == "map":
            MAPS_LOADED.add(arg)


FILES = []
conf_files("conf/maps_athena.conf", [], set())
conf_files("conf/import/map_conf.txt", FILES, set())
conf_files("npc/re/scripts_main.conf", FILES, set())
OUR_FILE = "npc/custom/playro/quest_objects_data.txt"
FILES = [f for f in FILES if f != OUR_FILE]

# --- script text helpers


def strip_comments(text):
    """Comments out, strings kept (same length is not needed)"""
    out = []
    i, n = 0, len(text)
    while i < n:
        c = text[i]
        if c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            out.append(text[i:j + 1])
            i = j + 1
        elif text.startswith("//", i):
            j = text.find("\n", i)
            i = n if j < 0 else j
        elif text.startswith("/*", i):
            j = text.find("*/", i + 2)
            i = n if j < 0 else j + 2
        else:
            out.append(c)
            i += 1
    return "".join(out)


def match_close(text, i, open_c="{", close_c="}"):
    """Index of the bracket closing the one at text[i] (strings skipped), or -1"""
    depth = 0
    n = len(text)
    while i < n:
        c = text[i]
        if c == '"':
            j = i + 1
            while j < n and text[j] != '"':
                j += 2 if text[j] == "\\" else 1
            i = j + 1
            continue
        if c == open_c:
            depth += 1
        elif c == close_c:
            depth -= 1
            if depth == 0:
                return i
        i += 1
    return -1


HEADER = re.compile(r"^([\w@-]+),(\d+),(\d+),(\d+)\t(script|duplicate\(([^)]+)\))\t([^\t]+)\t([^,{\t\r\n]+)"
                    r"(?:,(-?\d+),(-?\d+))?", re.M)
FLOAT = re.compile(r"^-\tscript\t([^\t]+)\t([^,{\t\r\n]+)", re.M)
FUNC = re.compile(r"^function\tscript\t([^\t]+)\t", re.M)
OTHER = re.compile(r"^([\w@-]+),(\d+),(\d+),(\d+)\t(shop|cashshop|itemshop|pointshop|marketshop|trader|warp\d?)\t",
                   re.M)


def exname(name):
    return name.split("::")[-1].strip() if "::" in name else name.strip()


def display(name):
    return name.split("::")[0].split("#")[0].strip()


functions = {}    # name -> body of a `function script` (callable from anywhere)
bodies = {}       # exname -> body text (comments stripped), for scripts (placed and floating)
placed = []       # dict per NPC on a map
names = Counter()  # exname -> how many NPCs carry it

for f in FILES:
    full = os.path.join(SERVER, f)
    if not os.path.exists(full):
        continue
    raw = open(full, encoding="latin-1").read()
    text = strip_comments(raw)
    for m in FLOAT.finditer(text):
        name = m.group(1)
        brace = text.find("{", m.end())
        end = match_close(text, brace) if brace >= 0 else -1
        if end > 0:
            bodies[exname(name)] = text[brace + 1:end]
        names[exname(name)] += 1
    for m in OTHER.finditer(text):
        pass
    for m in FUNC.finditer(text):
        brace = text.find("{", m.end())
        end = match_close(text, brace) if brace >= 0 else -1
        if end > 0:
            functions[m.group(1)] = text[brace + 1:end]
    for m in HEADER.finditer(text):
        mp, x, y, d, kind, src, name, sprite, xs, ys = m.groups()
        ex = exname(name)
        names[ex] += 1
        rec = dict(map=mp, x=int(x), y=int(y), name=name, ex=ex, sprite=sprite.strip(), file=f,
                   line=text.count("\n", 0, m.start()) + 1, src=exname(src) if src else None,
                   area=(int(xs), int(ys)) if xs is not None else None)
        if not src:
            brace = text.find("{", m.end())
            end = match_close(text, brace) if brace >= 0 else -1
            if end > 0:
                bodies[ex] = text[brace + 1:end]
        placed.append(rec)

# --- what an NPC's sprite is

# The sprites that are things, not people (hand-checked: every sprite the hide-capable NPCs and the people skipped
# with a quest check use, d57o; a sprite not matched here counts as a person and is never hidden). Words of the
# sprite constant (4_SOIL, 4_EP18_WAGON...); a person's sprite (4_EP16_AGNES, 4_DRACULA, 4_LGTSCIENCE) has none,
# nor do the talking things of the later episodes (4_EP17_BASIC_B the Beta robots, 4_EP17_TABLET Smart Elly,
# 4_EP17_SWEETY, 4_EP18_MARAM, 4_MOONLIGHT a prisoner): they are characters
PROP_WORDS = set("""SOIL TRACE POINT ENERGY CREEPER WOODPILE ROPEPILE BOARD BOARD2 BOARD3 BOX CRACK BARREL BOOK WAGON FOOD
FLOWER HALFFLOWER EGG STONE ROCK TREE BUSH GRASS PILE CART SIGN STATUE ALTAR CRYSTAL ORB LAMP TORCH FIRE WELL GATE
DOOR CHAIR TABLE BED DESK SHELF POT JAR CHEST SACK BAG BOTTLE HOLE BONE SKULL CORPSE TOMB GRAVE CANDLE MIRROR BALL
BOMB TRAP DEVICE MACHINE CONSOLE PANEL SWITCH LEVER PILLAR COLUMN MAGICPOWER GC109 BULLETIN DUST MUD PUDDLE SEED
FRUIT HERB MUSHROOM BUCKETS BUCKET""".split())
JT = {}
try:
    hpp = open(os.path.join(ROOT, "server", "src", "map", "npc.hpp"), encoding="latin-1").read()
    block = hpp[hpp.index("enum e_job_types"):]
    block = block[:block.index("};")]
    v = -1
    for m in re.finditer(r"^\s*(\w+)\s*(?:=\s*(\d+))?\s*,", block, re.M):
        v = int(m.group(2)) if m.group(2) else v + 1
        if m.group(1).startswith("JT_"):
            JT[str(v)] = m.group(1)[3:]
except (OSError, ValueError):
    pass
INVISIBLE = {"HIDDEN_NPC", "HIDDEN_WARP_NPC", "WARPNPC", "FAKE_NPC", "-1"}


def sprite_kind(sp):
    """prop / spot (CLEAR_NPC: no picture, its name shown) / never (never drawn: hiding gains nothing) / person"""
    sp = JT.get(sp, sp)
    if sp in INVISIBLE:
        return "never"
    if sp == "CLEAR_NPC":
        return "spot"
    if sp.startswith("4_") and not re.match(r"4_(M|F)_", sp) and PROP_WORDS & set(re.split(r"_|\d+$", sp[2:])):
        return "prop"
    return "person"


# --- the condition grammar

PARAMS = set()
CONSTS = set()
try:
    sc = open(os.path.join(ROOT, "server", "src", "map", "script_constants.hpp"), encoding="latin-1").read()
    PARAMS = set(re.findall(r'export_parameter\("([A-Za-z_]\w*)"', sc))
    CONSTS = set(re.findall(r'export_(?:deprecated_)?constant2?\(\s*"?([A-Za-z_]\w*)', sc))
except OSError:
    pass
QUEST_FUNCS = {"checkquest", "isbegin_quest", "questprogress"}
QUEST_CONSTS = {"HUNTING", "PLAYTIME", "HAVEQUEST"}
TOKEN = re.compile(r"\s*(?:(\d+)|([#$.@']*[A-Za-z_][\w$]*)|(&&|\|\||==|!=|<=|>=|[<>!(),\-+]))")


def check_cond(cond):
    """(ok, why, quest ids, vars) for a condition text"""
    pos, quests, vars_ = 0, set(), set()
    toks = []
    while pos < len(cond):
        if cond[pos:].strip() == "":
            break
        m = TOKEN.match(cond, pos)
        if not m or m.end() == pos:
            return False, f"token {cond[pos:pos + 12]!r}", quests, vars_
        toks.append(m.groups())
        pos = m.end()
    for i, (num, ident, op) in enumerate(toks):
        if ident:
            nxt = toks[i + 1][2] if i + 1 < len(toks) else None
            if nxt == "(":
                if ident not in QUEST_FUNCS:
                    return False, f"function {ident}", quests, vars_
                if i + 2 < len(toks) and toks[i + 2][0]:
                    quests.add(int(toks[i + 2][0]))
                else:
                    return False, f"{ident} of a non-number", quests, vars_
                continue
            if ident in QUEST_CONSTS:
                continue
            if ident[0] in "$.@'" or "@" in ident or ident.startswith("#"):
                return False, f"variable {ident} (not the character's own)", quests, vars_
            if ident in PARAMS or ident in CONSTS:
                return False, f"parameter/constant {ident}", quests, vars_
            if ident.endswith("$"):
                return False, f"string variable {ident}", quests, vars_
            vars_.add(ident)
    if not quests and not vars_:
        return False, "no quest or variable in it", quests, vars_
    return True, "", quests, vars_


def mentions_quest(cond):
    """Whether a condition reads the quest log or a character variable at all (a weight check alone does not)"""
    if re.search(r"\b(checkquest|isbegin_quest|questprogress)\s*\(", cond):
        return True
    for m in re.finditer(r"(?<![\w.@$'#])([A-Za-z_]\w*)\b(?!\s*\()", re.sub(r'"[^"]*"', "", cond)):
        w = m.group(1)
        if w not in PARAMS and w not in CONSTS and w not in QUEST_CONSTS:
            return True
    return False


# --- the statement reader (the body's first statements)


def skip_ws(t, i):
    while i < len(t) and t[i] in " \t\r\n":
        i += 1
    return i


def read_stmt(t, i):
    """(kind, text, end): a block {..}, an if (with its whole else chain), a label, or a plain statement up to ;"""
    i = skip_ws(t, i)
    if i >= len(t):
        return None, "", i
    if t[i] == "{":
        e = match_close(t, i)
        return "block", t[i + 1:e], e + 1
    m = re.match(r"(\w+)\s*:(?!:)", t[i:])
    if m and not t[i:].startswith("default"):
        return "label", m.group(1), i + m.end()
    if re.match(r"if\s*\(", t[i:]):
        p = t.index("(", i)
        e = match_close(t, p, "(", ")")
        cond = t[p + 1:e]
        kind, body, j = read_stmt(t, e + 1)
        branches = [(cond, kind, body)]
        k = skip_ws(t, j)
        while re.match(r"else\b", t[k:]):
            k2 = skip_ws(t, k + 4)
            if re.match(r"if\s*\(", t[k2:]):
                p = t.index("(", k2)
                e = match_close(t, p, "(", ")")
                c2 = t[p + 1:e]
                kind, body, j = read_stmt(t, e + 1)
                branches.append((c2, kind, body))
            else:
                kind, body, j = read_stmt(t, k2)
                branches.append((None, kind, body))
            k = skip_ws(t, j)
        return "if", branches, j
    # a plain statement: up to the ; outside strings and brackets
    j, depth = i, 0
    while j < len(t):
        c = t[j]
        if c == '"':
            j += 1
            while j < len(t) and t[j] != '"':
                j += 2 if t[j] == "\\" else 1
        elif c in "([":
            depth += 1
        elif c in ")]":
            depth -= 1
        elif c == ";" and depth == 0:
            return "stmt", t[i:j].strip(), j + 1
        elif c == "{" and depth == 0:
            # a switch / for / while with a block
            e = match_close(t, j)
            return "compound", t[i:e + 1], e + 1
        j += 1
    return "stmt", t[i:].strip(), len(t)


EXIT = re.compile(r"^(end|close|close2|close3|return)$")
TALK = re.compile(r"^(mes\b|next$|npctalk\b|cutin\b|emotion\b|specialeffect\b)")


def branch_kind(kind, body):
    """silent / talk (only says something, then ends) / None (does something or goes on)"""
    stmts = []
    if kind == "stmt":
        stmts = [body]
    elif kind == "block":
        i = 0
        while True:
            k, s, i = read_stmt(body, i)
            if k is None:
                break
            if k != "stmt":
                return None
            stmts.append(s)
    else:
        return None
    if not stmts or not EXIT.match(stmts[-1].replace(" ", "")):
        return None
    talk = False
    for s in stmts[:-1]:
        s2 = s.strip()
        if EXIT.match(s2):
            return None
        if TALK.match(s2):
            talk = True
            continue
        return None
    return "talk" if talk else "silent"


def neg(c):
    return f"!({c.strip()})"


def gate(body):
    """The NPC's early exit: (cond text, silent|talk, why-not). The click runs from the body's start.

    Read in order, the body's first statements may be:
      - an exit: `if (A) end;` (or a block that only talks, then ends): ends whenever A holds;
      - a gate: `if (C) { ..does something.. }` (an else-if chain of them, branches that only talk allowed): does
        something only while C holds;
      - and then, at last, a plain tail that only talks (mes, next, npctalk...) and ends.
    The NPC does nothing but end (or talk) when an exit before any gate holds, or when no gate's condition holds
    and the tail ends. Anything else (a switch, a loop, a statement that does something, an else that does
    something) stops the reading: no gate past it counts, and with no exit to end on, no condition.
    """
    i = 0
    early = []      # (cond, kind) of exits before any gate
    doing = []      # conditions of the gates' branches that do something
    talk = False
    while True:
        k, s, j = read_stmt(body, i)
        if k == "if":
            branches = s
            kinds = [branch_kind(bk, bb) for _, bk, bb in branches]
            if branches[-1][0] is None and not kinds[-1]:
                break  # an else that does something: no condition skips it
            if all(kinds):
                if not doing:
                    early += [(c, kd) for (c, _, _), kd in zip(branches, kinds) if c is not None]
                talk = talk or any(kd == "talk" for kd in kinds)
                if branches[-1][0] is None:
                    # if (A) exit else exit: the NPC always ends here
                    return finish(early, doing, "talk" if talk else "silent")
                i = j
                continue
            doing += [c for (c, _, _), kd in zip(branches, kinds) if not kd]
            talk = talk or any(kd == "talk" for kd in kinds if kd)
            if branches[-1][0] is None:
                # the else only talks or ends: past this chain nothing runs when no gate holds
                return finish(early, doing, "talk" if (talk or kinds[-1] == "talk") else "silent")
            i = j
            continue
        if k == "stmt":
            st = s.replace(" ", "")
            if EXIT.match(st):
                return finish(early, doing, "talk" if talk else "silent")
            if TALK.match(s.strip()):
                talk = True
                i = j
                continue
        break
    return finish(early, [], None) if early else (None, None, "no quest check first")


def split_top(cond, op):
    """cond's operands at the top level of `op` (&& or ||), outer brackets taken off; [cond] when there is none"""
    c = cond.strip()
    while c.startswith("(") and match_close(c, 0, "(", ")") == len(c) - 1:
        c = c[1:-1].strip()
    parts, depth, last, i = [], 0, 0, 0
    other = "||" if op == "&&" else "&&"
    while i < len(c):
        ch = c[i]
        if ch == '"':
            j = i + 1
            while j < len(c) and c[j] != '"':
                j += 2 if c[j] == "\\" else 1
            i = j + 1
            continue
        if ch == "(":
            depth += 1
        elif ch == ")":
            depth -= 1
        elif depth == 0 and c.startswith(op, i):
            parts.append(c[last:i])
            last = i + 2
            i += 2
            continue
        elif depth == 0 and c.startswith(other, i):
            return [cond]  # mixed at the top level: not split
        i += 1
    parts.append(c[last:])
    return [p.strip() for p in parts]


def narrow_doing(c):
    """A gate's condition C = A && X with X unreadable (an item count, the job): the gate runs only while A holds,
    so `!A` is a safe hide condition (it hides a little less often than `!C` would)"""
    if check_cond(c)[0]:
        return c
    keep = [p for p in split_top(c, "&&") if check_cond(p)[0]]
    return " && ".join(f"({p})" for p in keep) if keep and len(split_top(c, "&&")) > 1 else c


def narrow_exit(c):
    """An exit's condition E = A || X with X unreadable: A alone still means the NPC ends"""
    if check_cond(c)[0]:
        return c
    keep = [p for p in split_top(c, "||") if check_cond(p)[0]]
    return " || ".join(f"({p})" for p in keep) if keep and len(split_top(c, "||")) > 1 else c


def finish(early, doing, tail):
    """The hide condition from the exits before any gate and the gates (see gate)"""
    exits = [(narrow_exit(c), kd) for c, kd in early]
    if doing and tail:
        exits.append((" && ".join(neg(narrow_doing(c)) for c in doing), tail))
    if not exits:
        return None, None, "no quest check first"
    # the exits do nothing but end (or talk): the NPC ends whenever ANY of them holds, so hiding it while one that
    # reads only the quest log / character variables holds is safe; the others (a weight check, an item count) are
    # left out of the condition (the object then shows a little more often than it could hide)
    good = [(c, kd) for c, kd in exits if check_cond(c)[0]]
    if not good:
        return exits[-1][0], exits[-1][1], ""
    conds = [c for c, _ in good]
    kind = "talk" if any(kd == "talk" for _, kd in good) else "silent"
    cond = conds[0].strip() if len(conds) == 1 else " || ".join(f"({c.strip()})" for c in conds)
    return cond, kind, ""


def labels(body):
    return set(re.findall(r"(?m)^\s*(On\w+)\s*:", body))


def oninit_hides(body):
    m = re.search(r"(?m)^\s*OnInit\s*:", body)
    if not m:
        return False
    rest = body[m.end():]
    nxt = re.search(r"(?m)^\s*On\w+\s*:", rest)
    block = rest[:nxt.start()] if nxt else rest
    return bool(re.search(r"\b(cloakonnpc|disablenpc|hideonnpc)\b", block))


def self_hides(body):
    return bool(re.search(r"\b(cloakonnpcself|cloakonnpc|disablenpc|hideonnpc)\b", body))


# --- who writes a character variable: an object hidden by a variable must not wait for a change made on its own
# map (the server script looks again only at a map load and at a quest change). The writers of each variable: the
# placed NPCs (map, unique name; a duplicate writes through its source's code) and "anywhere" (a floating NPC or a
# function, which any map may run)


def writes(body):
    out = set()
    for m in re.finditer(r"\bset\s*\(?\s*([A-Za-z_]\w*)\s*,", body):
        out.add(m.group(1))
    for m in re.finditer(r"(?<![\w.@$'#])([A-Za-z_]\w*)\s*(?:\+\+|--|[-+*/]?=(?!=))", body):
        out.add(m.group(1))
    return out


writers = defaultdict(set)
src_writes = {k: writes(b) for k, b in bodies.items()}
placed_keys = {r["ex"] for r in placed}
for k, ws in src_writes.items():
    if k not in placed_keys:
        for w in ws:
            writers[w].add(("*", k))
for name, b in functions.items():
    for w in writes(b):
        writers[w].add(("*", "function " + name))
for r in placed:
    for w in src_writes.get(r["src"] or r["ex"], ()):
        writers[w].add((r["map"], r["ex"]))


def var_unsafe(rec):
    """Why the object's variables could change on its own map without a quest change (None: they can't)"""
    for v in rec["vars"]:
        for mp, who in sorted(writers.get(v, ())):
            if mp == "*":
                return f"{v} is set by {who} (any map)"
            if mp == rec["map"] and who != rec["ex"]:
                return f"{v} is set by {who} on the same map"
            if mp == rec["map"] and rec["src"]:
                return f"{v} is set by its shared code ({rec['src']})"
    return None


# --- hand decisions

hand = {}
if os.path.exists(HAND):
    for line in open(HAND, encoding="utf-8"):
        if not line.strip() or line.startswith("#"):
            continue
        parts = line.rstrip("\n").split("\t")
        if len(parts) >= 2:
            hand[parts[0]] = (parts[1], parts[2] if len(parts) > 2 else "")


def hand_of(ex):
    """The hand decision for a unique name (the file's names may end in * for a group: Suspicious Heap of Earth#*)"""
    if ex in hand:
        return hand[ex]
    for pat, d in hand.items():
        if "*" in pat and fnmatch.fnmatchcase(ex, pat):
            return d
    return None

# --- the survey

rows = []      # hide-capable
skipped = []   # (rec, why)
unsure = []    # (rec, why): a quest-like object the parser could not decide
stats = Counter()

for rec in placed:
    if rec["map"] not in MAPS_LOADED or re.match(r"^\d+@", rec["map"]):
        continue  # instance maps: their NPCs are copied per instance under other names
    ex = rec["ex"]
    body = bodies.get(rec["src"] or ex)
    stats["placed"] += 1
    if body is None:
        continue
    kind = sprite_kind(rec["sprite"])
    rec["kind"] = kind
    h = hand_of(ex)
    if ex.startswith("#tr") or rec["sprite"] in ("4_TREASURE_BOX", "10005"):
        skipped.append((rec, "achievement treasure chest (meant to be found)"))
        continue
    if re.search(r"\b(callfunc|callsub)\s*\(?\s*\"F_Kafra", body) or "F_KafSet" in body:
        skipped.append((rec, "Kafra"))
        continue
    cond, gkind, why = gate(body)
    if not cond:
        stats["no gate"] += 1
        continue
    ok, why, quests, vars_ = check_cond(cond)
    rec.update(cond=cond, gkind=gkind, quests=sorted(quests), vars=sorted(vars_))
    if not ok:
        if kind in ("prop", "spot") and mentions_quest(cond):
            unsure.append((rec, f"its first check uses {why}"))
        else:
            stats["no gate"] += 1
        continue
    reason = None
    if kind == "person":
        reason = "a person (only props and spots are objects)"
    elif kind == "never":
        reason = "never drawn (nothing to hide)"
    elif labels(body) & {"OnTouch", "OnTouch_"} or (rec["area"] and rec["area"][0] > 0):
        reason = "walk-in trigger (a cloak would stop it)"
    elif oninit_hides(body):
        reason = "hidden by its own script at start"
    elif gkind == "talk" and kind == "spot":
        reason = "an invisible spot that says something off the quest (lore)"
    elif names[ex] > 1:
        reason = f"unique name {ex!r} not unique"
    if h:
        decision, hwhy = h
        rec["hand"] = hwhy
        if decision == "keep":
            skipped.append((rec, f"hand: {hwhy}"))
            continue
        if decision == "hide":
            reason = None
    if reason:
        skipped.append((rec, reason))
        continue
    rec["selfhide"] = self_hides(body)
    # d57o (playtest): a variable that something on the object's own map (or a function) may set is watched: the
    # map server runs OnPCQuestVarEvent when it changes (prswatchreg, PlayRO's C++ 20261116); without that C++ such
    # an object is not hidden (quest_objects.txt: $@QH_watch_on)
    rec["watch"] = var_unsafe(rec)
    rows.append(rec)

# hand: hide rows the parser left unsure
for rec, why in list(unsure):
    h = hand_of(rec["ex"])
    if h and h[0] == "hide":
        unsure.remove((rec, why))
        rec["hand"] = h[1]
        rec["cond"] = h[2] if False else rec["cond"]
        skipped.append((rec, f"hand-hide needs a condition the parser accepts ({why}): left visible"))
    elif h and h[0] == "keep":
        unsure.remove((rec, why))
        skipped.append((rec, f"hand: {h[1]}"))

# --- the data file

by_map = defaultdict(list)
for r in rows:
    by_map[r["map"]].append(r)

out = [
    "//===== PlayRO ================================================================",
    "//= qh (d57o): the quest objects a player off their quest never sees: the table.",
    "//= GENERATED by ios/scripts/quest-objects.py (PlayRO repo) from the npc scripts",
    "//= the server loads; do not edit (hand decisions: ios/scripts/quest-objects-hand.tsv).",
    "//= Read by quest_objects.txt:",
    "//=   F_QH_Map(<map>)   sets @qh_n$[] (unique names), @qh_i[] (row ids), @qh_w[]",
    "//=                     (1: its variable may change on its own map: hidden only",
    "//=                     with the variable watch, $@QH_watch_on) and @qh_s[] (1: its",
    "//=                     own script hides it when tapped) of the attached player",
    "//=                     for that map; returns the count",
    "//=   F_QH_Maps         sets $@QH_maps$[]: the maps with objects (their loadevent flag)",
    "//=   F_QH_O<row>()     1 when the attached player is off that object's quest:",
    "//=                     the object's own first check (its script ends there)",
    "//=   F_QH_Quests(<row>) its quest ids, \"14610,14611\" (for the client's note)",
    f"//= {len(rows)} objects on {len(by_map)} maps.",
    "//==============================================================================",
    "",
]
idx = {}
for n, r in enumerate(sorted(rows, key=lambda r: (r["map"], r["ex"]))):
    idx[id(r)] = n
    r["row"] = n

out.append("function\tscript\tF_QH_Map\t{")
out.append("\tdeletearray @qh_n$;")
out.append("\tdeletearray @qh_i;")
out.append("\tdeletearray @qh_w;")
out.append("\tdeletearray @qh_s;")
out.append("\t.@m$ = getarg(0);")
for mp in sorted(by_map):
    rs = sorted(by_map[mp], key=lambda r: r["row"])
    out.append(f'\tif (.@m$ == "{mp}") {{')
    for k in range(0, len(rs), 8):
        part = rs[k:k + 8]
        out.append(f"\t\tsetarray @qh_n$[{k}], " + ", ".join('"' + r["ex"].replace('"', '\\"') + '"' for r in part) + ";")
        out.append(f"\t\tsetarray @qh_i[{k}], " + ", ".join(str(r["row"]) for r in part) + ";")
        out.append(f"\t\tsetarray @qh_w[{k}], " + ", ".join("1" if r["watch"] else "0" for r in part) + ";")
        out.append(f"\t\tsetarray @qh_s[{k}], " + ", ".join("1" if r["selfhide"] else "0" for r in part) + ";")
    out.append(f"\t\treturn {len(rs)};")
    out.append("\t}")
out.append("\treturn 0;")
out.append("}")
out.append("")
out.append("function\tscript\tF_QH_Maps\t{")
ms = sorted(by_map)
for k in range(0, len(ms), 10):
    out.append(f"\tsetarray $@QH_maps$[{k}], " + ", ".join(f'"{m}"' for m in ms[k:k + 10]) + ";")
out.append("\treturn;")
out.append("}")
out.append("")
# one function a row (a map load calls only its own map's: no walk through a switch of every row)
for r in sorted(rows, key=lambda r: r["row"]):
    cond = re.sub(r"\s+", " ", r["cond"])
    note = f"// {r['map']} {r['x']},{r['y']} {r['ex']} ({r['sprite']}; {r['file']}:{r['line']})"
    if r.get("hand"):
        note += f" hand-checked: {r['hand']}"
    out.append(note)
    out.append(f"function\tscript\tF_QH_O{r['row']}\t{{ return ({cond}) ? 1 : 0; }}")
out.append("")
watched_rows = [r["row"] for r in rows if r["watch"]]
out.append("function\tscript\tF_QH_Quests\t{")
out.append("\tswitch (getarg(0)) {")
for r in sorted(rows, key=lambda r: r["row"]):
    out.append(f'\tcase {r["row"]}: return "{",".join(str(q) for q in r["quests"])}";')
out.append("\t}")
out.append('\treturn "";')
out.append("}")
out.append("")
selfs = [r["row"] for r in rows if r["selfhide"]]
open(OUT, "w", encoding="latin-1").write("\n".join(out) + "\n")  # the scripts' own bytes (EUC-KR marks)

all_vars = sorted({v for r in rows for v in r["vars"]})
WATCH = os.path.join(os.path.dirname(OUT), "quest_objects_watch.txt")
w = [
    "//===== PlayRO ================================================================",
    "//= qh (d57o): the quest variables the quest objects' checks read, watched by",
    "//= the map server (prswatchreg, PlayRO's C++ 20261116): a change of one runs",
    "//= OnPCQuestVarEvent (quest_objects.txt looks at the current map again).",
    "//= GENERATED by ios/scripts/quest-objects.py; do not edit. Needs PlayRO's C++:",
    "//= on stock rAthena this file does not load, $@QH_watch_on stays 0 and the",
    "//= objects whose variable may change on their own map are never hidden.",
    "//==============================================================================",
    "",
    "-\tscript\tPlayRO_QuestObjWatch\t-1,{",
    "\tend;",
    "",
    "OnInit:",
]
for k in range(0, len(all_vars), 6):
    w.append("\tprswatchreg " + ", ".join(f'"{v}"' for v in all_vars[k:k + 6]) + ";")
w += ["\t$@QH_watch_on = 1;",
      f'\tdebugmes "PlayRO qh: {len(all_vars)} quest variables watched";',
      "\tend;", "}"]
open(WATCH, "w", encoding="latin-1").write("\n".join(w) + "\n")

# --- counts and the report

by_sprite = Counter(r["sprite"] for r in rows)
skip_why = Counter(re.sub(r" '.*", "", w) for _, w in skipped)
print(f"{OUT}: {len(rows)} hide-capable objects on {len(by_map)} maps "
      f"({sum(1 for r in rows if r['gkind'] == 'silent')} silent off the quest, "
      f"{sum(1 for r in rows if r['gkind'] == 'talk')} only say a line; "
      f"{sum(1 for r in rows if r['vars'])} check a variable, {len(watched_rows)} of them watched ({len(all_vars)} variables); "
      f"{len(selfs)} hide themselves; "
      f"{sum(1 for r in rows if r.get('hand'))} hand-checked)")
print(f"  sprites: {dict(by_sprite.most_common(12))}")
print(f"  skipped with a quest check first: {sum(skip_why.values())}: {dict(skip_why.most_common())}")
print(f"  unsure (prop/spot, a first check the parser can't evaluate): {len(unsure)}")
def flat(c):
    return re.sub(r"\s+", " ", c)


if REPORT:
    with open(REPORT, "w") as fh:
        fh.write("# HIDE\n")
        for r in sorted(rows, key=lambda r: r["row"]):
            fh.write(f"{r['map']}\t{r['x']},{r['y']}\t{r['ex']}\t{r['sprite']}\t{r['gkind']}\t"
                     f"{','.join(map(str, r['quests']))}\t{','.join(r['vars'])}\t{int(r['selfhide'])}\t"
                     f"{flat(r['cond'])}\t{r['file']}:{r['line']}\t{r.get('hand', '')}\n")
        fh.write("# SKIPPED\n")
        for r, w in skipped:
            fh.write(f"{r['map']}\t{r['x']},{r['y']}\t{r['ex']}\t{r['sprite']}\t{w}\t"
                     f"{flat(r.get('cond', ''))}\t{r['file']}:{r['line']}\n")
        fh.write("# UNSURE\n")
        for r, w in unsure:
            fh.write(f"{r['map']}\t{r['x']},{r['y']}\t{r['ex']}\t{r['sprite']}\t{w}\t"
                     f"{flat(r.get('cond', ''))}\t{r['file']}:{r['line']}\n")
