#!/usr/bin/env python3
"""Lists a GRF's file names (0x200 and 0x300 tables, as upstream lib/formats/src/grf.rs reads them), decoded from
CP949, one per line, lowercase with "/". Read only. Usage: grf-list.py <file.grf> [prefix]"""
import struct
import sys
import zlib

path, prefix = sys.argv[1], (sys.argv[2].lower() if len(sys.argv) > 2 else "")
with open(path, "rb") as f:
    header = f.read(46)
    version = struct.unpack_from("<I", header, 42)[0]
    count = struct.unpack_from("<I", header, 38)[0]
    if version == 0x300:
        offset = struct.unpack_from("<Q", header, 30)[0]
        wide = True
    else:
        offset = struct.unpack_from("<I", header, 30)[0]
        count = count - struct.unpack_from("<I", header, 34)[0] - 7
        wide = False
    f.seek(46 + offset)
    if version == 0x300:
        f.read(4)
    comp, real = struct.unpack("<II", f.read(8))
    table = zlib.decompress(f.read(comp))
pos = 0
for _ in range(count):
    end = table.index(b"\0", pos)
    name = table[pos:end].decode("cp949", "replace").replace("\\", "/").lower()
    pos = end + 1 + 4 + 4 + 4 + 1 + (8 if wide else 4)
    if name.startswith(prefix):
        print(name)
