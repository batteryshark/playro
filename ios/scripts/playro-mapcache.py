#!/usr/bin/env python3
"""Builds a rAthena map cache (db/import/map_cache.dat) from .gat/.rsw files, as rAthena's src/tool/mapcache.cpp
does: per cell the gat type, walkable cells under the rsw's water level turned into walkable water (3), zlib.
Read only on its inputs. Usage: playro-mapcache.py OUT.dat DIR MAP [MAP ...]  (DIR holds MAP.gat and MAP.rsw)"""
import os
import struct
import sys
import zlib

RSW_NO_WATER = 1000000


def water_level(rsw):
    if rsw[:4] != b"GRSW":
        return RSW_NO_WATER
    version = (rsw[4] << 8) | rsw[5]
    if version < 0x104 or version > 0x205:
        return RSW_NO_WATER
    off = 171 if version >= 0x205 else 167 if version >= 0x202 else 166
    return int(struct.unpack_from("<f", rsw, off)[0])


def cells(gat, water):
    xs, ys = struct.unpack_from("<II", gat, 6)
    out = bytearray(xs * ys)
    off = 14
    for i in range(xs * ys):
        height = struct.unpack_from("<f", gat, off)[0]
        kind = struct.unpack_from("<I", gat, off + 16)[0]
        off += 20
        if kind == 0 and water != RSW_NO_WATER and height > water:
            kind = 3
        out[i] = kind & 0xFF
    return xs, ys, bytes(out)


def main():
    out, src, maps = sys.argv[1], sys.argv[2], sys.argv[3:]
    body = b""
    for name in maps:
        gat = open(os.path.join(src, name + ".gat"), "rb").read()
        rsw = open(os.path.join(src, name + ".rsw"), "rb").read()
        xs, ys, data = cells(gat, water_level(rsw))
        packed = zlib.compress(data)
        body += struct.pack("<12shhi", name.encode()[:11], xs, ys, len(packed)) + packed
        print(f"{name}: {xs}x{ys}, {len(packed)} bytes")
    header = struct.pack("<IHH", 8 + len(body), len(maps), 0)
    open(out, "wb").write(header + body)


if __name__ == "__main__":
    main()
