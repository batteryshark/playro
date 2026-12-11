#!/usr/bin/env python3
"""Cell types of maps from rAthena's map caches (db/map_cache.dat, then db/re/map_cache.dat, which wins), as the
map server reads them: 0 walkable, 1 wall, 3 walkable water, 5 cliff (gat types).

  map-cells.py SERVER_DIR MAP_A MAP_B X,Y ...   both maps' sizes, each cell's type on both, whether the maps'
                                                cells are all the same, and the nearest walkable cell on MAP_B
                                                for a cell that is not walkable there
"""
import struct
import sys
import zlib


def read_cache(path, maps):
    data = open(path, "rb").read()
    count = struct.unpack_from("<H", data, 4)[0]
    off = 8
    for _ in range(count):
        name = data[off:off + 12].split(b"\0")[0].decode()
        xs, ys, length = struct.unpack_from("<hhi", data, off + 12)
        off += 20
        maps[name] = (xs, ys, data[off:off + length])
        off += length


def cells(maps, name):
    xs, ys, blob = maps[name]
    return xs, ys, zlib.decompress(blob)


def walkable(t):
    return t in (0, 3)


def main():
    root, a, b, *points = sys.argv[1:]
    maps = {}
    for p in ("db/map_cache.dat", "db/re/map_cache.dat"):
        read_cache(f"{root}/{p}", maps)
    ax, ay, ac = cells(maps, a)
    bx, by, bc = cells(maps, b)
    same = (ax, ay) == (bx, by) and ac == bc
    print(f"{a} {ax}x{ay}, {b} {bx}x{by}; all cells the same: {same}")
    if not same and (ax, ay) == (bx, by):
        diff = sum(1 for i in range(len(ac)) if ac[i] != bc[i])
        print(f"cells that differ: {diff} of {len(ac)}")
    for p in points:
        x, y = map(int, p.split(","))
        ta, tb = ac[x + y * ax], bc[x + y * bx]
        line = f"{x},{y}: {a} {ta}, {b} {tb}"
        if not walkable(tb):
            best = min(((dx * dx + dy * dy, x + dx, y + dy) for dx in range(-10, 11) for dy in range(-10, 11)
                        if 0 <= x + dx < bx and 0 <= y + dy < by and walkable(bc[x + dx + (y + dy) * bx])),
                       default=None)
            line += f"; nearest walkable on {b}: {best[1:] if best else 'none within 10'}"
        print(line)


main()
