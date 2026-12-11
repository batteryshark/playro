#!/usr/bin/env python3
"""The game-data package: your own game files (data/client) as one zip for Windows, Android and Linux devices.

usage: ios/scripts/build/gamedata.py make [DEST]   the package (cached in build/gamedata/; DEST: a hard link to it),
                                                   prints key and path
       ios/scripts/build/gamedata.py key           the version of the game files as they are now
       ios/scripts/build/gamedata.py add           record the current game files as the next version (g<N+1>) in
                                                   gamedata-versions.json (raise data_version.rs NEEDED only if the
                                                   apps need the new files)

The kRO client files (data.grf, official_data.grf, DATA.INI, BGM/, System/, data/: about 4.8 GB) are the same for every
build of the apps, so a device needs them once: PlayRO-gamedata-g<N>.zip, one PlayRO/ folder (stored: GRFs and mp3s do
not compress; Zip64) with PlayRO/DATA-VERSION ("g<N>"), which the apps check against ios/host/src/data_version.rs
NEEDED. Android extracts it in Download (Download/PlayRO); Windows next to PlayRO.exe; Linux in ~/Games/PlayRO.

<N> comes from gamedata-versions.json (beside this file): each version is a hash of the files' names and sizes. Game
files with no recorded version are packaged as g<NEEDED> (the version the apps of this checkout need).
"""
import hashlib
import json
import os
import re
import sys
import threading
import time
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
P = os.path.abspath(os.path.join(HERE, '..', '..', '..'))
VERSIONS = os.path.join(HERE, 'gamedata-versions.json')
NEEDED_RS = os.path.join(P, 'ios', 'host', 'src', 'data_version.rs')
KEEP = 2
_lock = threading.Lock()


class Missing(Exception):
    """no game files, or older than the apps need"""


CACHE = os.path.join(P, 'build', 'gamedata', 'cache')
RELEASE = os.path.join(P, 'build', 'gamedata', 'release')


def sources():
    """(name in the zip under PlayRO/, path) of every game file, sorted (ios/scripts/common.sh's GAME_SRC and
    OFFICIAL_GRF: data/client by default)"""
    assets = os.environ.get('NOSTALRE_ASSETS') or os.path.join(P, 'data')
    src = os.environ.get('NOSTALRE_GAME_SRC') or os.path.join(assets, 'client')
    official = os.environ.get('NOSTALRE_OFFICIAL_GRF') or os.path.join(src, 'official_data.grf')
    if not os.path.isfile(os.path.join(src, 'data.grf')):
        raise Missing(f'gamedata: no data.grf in {src} (NOSTALRE_GAME_SRC)')
    out = []
    for item in ('data.grf', 'DATA.INI', 'BGM', 'System', 'data', 'official_data.grf'):
        path = os.path.join(src, item)
        if item == 'official_data.grf' and not os.path.isfile(path):
            path = official
        if os.path.isfile(path):
            out.append((item, path))
        elif os.path.isdir(path):
            for root, dirs, files in os.walk(path):
                dirs.sort()
                for f in files:
                    if f != '.DS_Store':
                        full = os.path.join(root, f)
                        out.append((item + '/' + os.path.relpath(full, path).replace(os.sep, '/'), full))
    return sorted(out)


def content_hash(files):
    h = hashlib.sha1()
    for name, path in files:
        st = os.stat(path)
        h.update(f'{name} {st.st_size}\n'.encode())
    return h.hexdigest()[:12]


def versions():
    return json.load(open(VERSIONS))['versions'] if os.path.exists(VERSIONS) else []


def needed():
    """data_version.rs NEEDED: the oldest package the apps of this build accept"""
    m = re.search(r'pub const NEEDED: u32 = (\d+);', open(NEEDED_RS).read())
    return int(m.group(1))


def key(files=None):
    """'g<N>' of the game files as they are now: a recorded version, else g<NEEDED>"""
    files = files or sources()
    h = content_hash(files)
    for v in versions():
        if v['hash'] == h:
            return v['key']
    return f'g{needed()}'


def number(k):
    return int(k.lstrip('g'))


def data_version_text(k):
    return (f'{k}\nPlayRO game data {k}: the Ragnarok Online (kRO) client files PlayRO plays with.\n'
            f'Windows and Android check this file: an app that needs newer files names the PlayRO-gamedata zip to get.\n')


def zip_name(k):
    return f'PlayRO-gamedata-{k}.zip'


def make_zip(files, k, out):
    t0 = time.time()
    tmp = out + '.part'
    if os.path.exists(tmp):
        os.remove(tmp)
    size = 0
    with zipfile.ZipFile(tmp, 'w', compression=zipfile.ZIP_STORED, allowZip64=True) as z:
        info = zipfile.ZipInfo('PlayRO/DATA-VERSION', date_time=(2026, 11, 17, 0, 0, 0))
        info.external_attr = 0o644 << 16
        z.writestr(info, data_version_text(k))
        for name, path in files:
            z.write(path, 'PlayRO/' + name)
            size += os.path.getsize(path)
    os.replace(tmp, out)
    return f'{len(files) + 1} files, {size / 1e9:.2f} GB, {time.time() - t0:.0f} s'


def sha256(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for chunk in iter(lambda: f.read(1 << 24), b''):
            h.update(chunk)
    return h.hexdigest()


def ensure():
    """(key, cached zip, sha256, note): the package of the current game files, made when it is not cached"""
    with _lock:
        files = sources()
        k = key(files)
        if number(k) < needed():
            raise Missing(f'gamedata: the game files are {k} but the apps need g{needed()} (data_version.rs NEEDED)')
        d = os.path.join(CACHE, k)
        z = os.path.join(d, zip_name(k))
        shaf = z + '.sha256'
        if os.path.exists(z) and os.path.exists(shaf):
            note = f'cache hit ({k})'
        else:
            os.makedirs(d, exist_ok=True)
            note = f'made {k}: ' + make_zip(files, k, z)
            open(shaf, 'w').write(sha256(z) + '\n')
        os.utime(d)
        for old in sorted((os.path.join(CACHE, x) for x in os.listdir(CACHE)), key=os.path.getmtime)[:-KEEP]:
            if os.path.isdir(old):
                import shutil
                shutil.rmtree(old, ignore_errors=True)
        return k, z, open(shaf).read().strip(), note  # callers in parallel share one zip (the lock)


def link(src, dst):
    os.makedirs(os.path.dirname(dst), exist_ok=True)
    if os.path.exists(dst):
        if os.path.samefile(src, dst):
            return
        os.remove(dst)
    try:
        os.link(src, dst)
    except OSError:
        import shutil
        shutil.copy(src, dst)


def publish(k, z, sha, release_dir):
    """the package into build/gamedata/release/ (its own SHA256SUMS) and release_dir told which one it goes with
    (.gamedata)"""
    dst = os.path.join(RELEASE, zip_name(k))
    if not os.path.exists(dst):
        link(z, dst)
    sums = os.path.join(RELEASE, 'SHA256SUMS')
    lines = [l for l in (open(sums).read().splitlines() if os.path.exists(sums) else []) if not l.endswith('  ' + zip_name(k))]
    lines.append(f'{sha}  {zip_name(k)}')
    open(sums, 'w').write('\n'.join(sorted(lines, key=lambda l: l.split('  ')[1])) + '\n')
    os.makedirs(release_dir, exist_ok=True)
    open(os.path.join(release_dir, '.gamedata'), 'w').write(k + '\n')
    return dst


def add():
    files = sources()
    h = content_hash(files)
    vs = versions()
    for v in vs:
        if v['hash'] == h:
            print(f'already {v["key"]} (hash {h})')
            return 0
    k = f'g{max([number(v["key"]) for v in vs] + [0]) + 1}'
    vs.append({'key': k, 'hash': h, 'files': len(files), 'bytes': sum(os.path.getsize(p) for _, p in files),
               'added': time.strftime('%Y-%m-%d')})
    json.dump({'about': 'the game-data package versions (ios/scripts/build/gamedata.py). '
                        'hash = sha1 of every file\'s name and size, first 12 hex digits.',
               'versions': vs}, open(VERSIONS, 'w'), indent=1)
    open(VERSIONS, 'a').write('\n')
    print(f'{k} (hash {h}): {os.path.relpath(VERSIONS, P)}')
    return 0


def main():
    try:
        return _main()
    except Missing as e:
        print(e, file=sys.stderr)
        return 1


def _main():
    cmd = sys.argv[1] if len(sys.argv) > 1 else 'key'
    if cmd == 'key':
        print(key())
    elif cmd == 'add':
        return add()
    elif cmd == 'make':
        k, z, sha, note = ensure()
        print(f'game data: {note}')
        if len(sys.argv) > 2:
            link(z, os.path.abspath(sys.argv[2]))
            z = os.path.abspath(sys.argv[2])
        print(f'{k} {z} sha256 {sha}')
    else:
        print(__doc__)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())
