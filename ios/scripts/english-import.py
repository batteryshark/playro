#!/usr/bin/env python3
"""Runs nostalRE launcher's scripts/import-english.py (unchanged; build-english.sh fetches it pinned) on this Mac's Python 3.9, whose tarfile has no
extraction filters (Python 3.12, backported to 3.9.17+): the script extracts the translation's dated compatibility
folders with filter="data". Here that filter's checks are done by hand before a plain extractall: no absolute
paths, no "..", only regular files and directories (the git archive of an untrusted checkout).

Usage: english-import.py <ROenglishRE checkout> <output game-data dir>
(luac5.1 on PATH for iteminfo_en.lub: ios/scripts/build-english.sh builds one from Lua 5.1.5)
"""

import os
import runpy
import sys
import tarfile
from pathlib import Path

UPSTREAM = Path(os.environ.get("PLAYRO_IMPORT_ENGLISH") or Path(__file__).resolve().parents[2] / "build" / "english" / "importer" / "scripts" / "import-english.py")

_extractall = tarfile.TarFile.extractall


def _checked_extractall(self, path=".", members=None, *, numeric_owner=False, filter=None):
    root = os.path.realpath(path)
    for member in self.getmembers():
        target = os.path.realpath(os.path.join(root, member.name))
        if os.path.isabs(member.name) or not (target == root or target.startswith(root + os.sep)):
            raise SystemExit(f"refusing archive member outside {root}: {member.name}")
        if not (member.isfile() or member.isdir()):
            raise SystemExit(f"refusing archive member that is not a file or folder: {member.name}")
    return _extractall(self, path, members, numeric_owner=numeric_owner)


if "filter" not in _extractall.__code__.co_varnames:
    tarfile.TarFile.extractall = _checked_extractall

sys.argv = [str(UPSTREAM)] + sys.argv[1:]
runpy.run_path(str(UPSTREAM), run_name="__main__")
