#!/usr/bin/env python3
"""Which maps the map server spawns monsters on, from the npc files it loads (rAthena renewal:
npc/re/scripts_main.conf and its imports, plus conf/import/map_conf.txt's npc: lines).

  check-spawns.py SERVER_DIR maps MAP...       loaded monster lines and total count per map, and the unloaded
                                               files that have spawns for it
  check-spawns.py SERVER_DIR reach MAP... [-d N]  maps reachable from MAP by warp npcs within N warps (default 2),
                                               each with its loaded monster count
"""
import os
import re
import sys
from collections import defaultdict, deque

MOB = re.compile(r"^([A-Za-z0-9_@-]+),\d+,\d+(?:,\d+,\d+)?\t(?:monster|boss_monster|miniboss_monster)\t[^\t]*\t(\d+),(\d+)")
WARP = re.compile(r"^([A-Za-z0-9_@-]+),\d+,\d+(?:,\d+)?\t(?:warp|warp2)\t[^\t]*\t\d+,\d+,([A-Za-z0-9_@-]+),\d+,\d+")


def loaded_files(root):
    seen, files = set(), []

    def conf(path):
        path = os.path.join(root, path)
        if path in seen or not os.path.exists(path):
            return
        seen.add(path)
        for line in open(path, encoding="latin-1"):
            line = line.split("//")[0].strip()
            if line.startswith("import:"):
                conf(line.split(":", 1)[1].strip())
            elif line.startswith("npc:"):
                f = line.split(":", 1)[1].strip()
                if f not in files:
                    files.append(f)
            elif line.startswith("delnpc:"):
                f = line.split(":", 1)[1].strip()
                if f in files:
                    files.remove(f)

    conf("npc/re/scripts_main.conf")
    conf("conf/import/map_conf.txt")
    return files


def scan(root, rel):
    mobs, warps = [], []
    path = os.path.join(root, rel)
    if not os.path.exists(path):
        return mobs, warps
    comment = False
    for line in open(path, encoding="latin-1"):
        s = line.rstrip("\n")
        if comment:
            if "*/" in s:
                comment, s = False, s.split("*/", 1)[1]
            else:
                continue
        if s.lstrip().startswith("/*") and "*/" not in s:
            comment = True
            continue
        if s.startswith("//"):
            continue
        m = MOB.match(s)
        if m:
            mobs.append((m.group(1), int(m.group(3)), s))
        w = WARP.match(s)
        if w:
            warps.append((w.group(1), w.group(2)))
    return mobs, warps


def main():
    root, cmd, *args = sys.argv[1:]
    files = loaded_files(root)
    loaded_mobs, warps = defaultdict(list), defaultdict(set)
    for f in files:
        mobs, ws = scan(root, f)
        for m, n, s in mobs:
            loaded_mobs[m].append((f, n))
        for a, b in ws:
            warps[a].add(b)
    print(f"{len(files)} npc files loaded")
    if cmd == "maps":
        everything = []
        for dirpath, _, names in os.walk(os.path.join(root, "npc")):
            everything += [os.path.relpath(os.path.join(dirpath, n), root) for n in names if n.endswith(".txt")]
        for m in args:
            lines = loaded_mobs.get(m, [])
            by_file = defaultdict(int)
            for f, n in lines:
                by_file[f] += n
            other = sorted(f for f in everything if f not in files and any(x[0] == m for x in scan(root, f)[0]))
            print(f"{m}: {len(lines)} loaded spawn lines, {sum(n for _, n in lines)} monsters"
                  f" {dict(by_file)}; unloaded files with spawns: {other}")
    elif cmd == "reach":
        depth = 2
        if "-d" in args:
            i = args.index("-d")
            depth = int(args[i + 1])
            args = args[:i] + args[i + 2:]
        dist = {m: 0 for m in args}
        q = deque(args)
        while q:
            m = q.popleft()
            if dist[m] >= depth:
                continue
            for b in sorted(warps[m]):
                if b not in dist:
                    dist[b] = dist[m] + 1
                    q.append(b)
        for m, d in sorted(dist.items(), key=lambda x: (x[1], x[0])):
            n = sum(n for _, n in loaded_mobs.get(m, []))
            print(f"{d} {m}: {n} monsters loaded; warps to {sorted(warps[m])}")


main()
