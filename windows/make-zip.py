"""The Windows package folder as one zip a friend unzips with Explorer (windows/build.sh zip).

usage: make-zip.py <folder> <zip> <top-level name>

Every file goes under one top-level folder (<name>\\...), so "Extract all" gives one PlayRO folder. ZIP64 (data.grf
alone is 3.7 GB); Explorer, 7-Zip and every current unzip read it. The game archives (.grf), the music (.mp3) and
anything already compressed are stored as they are (deflate would gain nothing and cost minutes); the rest is
deflated. The zip is written beside its final name and renamed when complete, so a half-written zip never sits there.
"""
import os
import sys
import time
import zipfile

STORED = {'.grf', '.mp3', '.ogg', '.wav', '.png', '.jpg', '.bmp', '.gat', '.gnd', '.rsw', '.rsm', '.spr', '.act',
          '.dat', '.db'}


def main():
    folder, out, top = sys.argv[1], sys.argv[2], sys.argv[3]
    t0 = time.time()
    tmp = out + '.part'
    if os.path.exists(tmp):
        os.remove(tmp)
    n = size = 0
    with zipfile.ZipFile(tmp, 'w', allowZip64=True) as z:
        for root, dirs, files in os.walk(folder):
            dirs.sort()
            for name in sorted(files):
                if name == '.DS_Store':
                    continue
                path = os.path.join(root, name)
                arc = top + '/' + os.path.relpath(path, folder).replace(os.sep, '/')
                ext = os.path.splitext(name)[1].lower()
                kind = zipfile.ZIP_STORED if ext in STORED else zipfile.ZIP_DEFLATED
                z.write(path, arc, compress_type=kind, compresslevel=6 if kind == zipfile.ZIP_DEFLATED else None)
                n += 1
                size += os.path.getsize(path)
    os.replace(tmp, out)
    print(f'{out}: {n} files, {size / 1e9:.2f} GB in, {os.path.getsize(out) / 1e9:.2f} GB zip, '
          f'{time.time() - t0:.0f} s')


if __name__ == '__main__':
    main()
