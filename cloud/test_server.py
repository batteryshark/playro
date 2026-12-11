#!/usr/bin/env python3
"""Checks playro_cloud.py's API: a local instance on a temp data folder (or BASE + TOKEN given: a deployed one).
  test_server.py                 local
  test_server.py BASE TOKEN      e.g. https://saves.example.net <test token>   (namespace emptied first? no:
                                 the deployed test only reads what is there and works from its current version)"""
import json, os, subprocess, sys, tempfile, time, urllib.request, urllib.error, hashlib

def call(base, token, method, path, body=None, headers=None):
    req = urllib.request.Request(base + path, data=body, method=method)
    if token:
        req.add_header("Authorization", "Bearer " + token)
    for k, v in (headers or {}).items():
        req.add_header(k, v)
    try:
        with urllib.request.urlopen(req, timeout=10) as r:
            data = r.read()
            return r.status, data, dict(r.headers)
    except urllib.error.HTTPError as e:
        return e.code, e.read(), dict(e.headers)

def j(res):
    return json.loads(res[1])

import sqlite3, tempfile as _tf
_blobs = {}
def blob(n):
    """a real little SQLite save, different for each n"""
    if n not in _blobs:
        p = _tf.mktemp(suffix=".db")
        con = sqlite3.connect(p); con.execute("CREATE TABLE t(id INTEGER PRIMARY KEY, v TEXT)"); con.execute("CREATE INDEX tv ON t(v)")
        con.executemany("INSERT INTO t(v) VALUES(?)", [(f"{n}-{i}",) for i in range(300)]); con.commit(); con.close()
        _blobs[n] = open(p, "rb").read(); os.remove(p)
    return _blobs[n]

def corrupt_blob():
    """a save whose index no longer matches its table (d33's kind of damage)"""
    b = bytearray(blob(250))
    p = _tf.mktemp(suffix=".db"); open(p, "wb").write(b)
    con = sqlite3.connect(p); con.execute("PRAGMA writable_schema=ON")
    root = con.execute("SELECT rootpage FROM sqlite_master WHERE name='tv'").fetchone()[0]; con.close()
    page = 4096 if b[16:18] == b"\x10\x00" else int.from_bytes(b[16:18], "big")
    start = (root - 1) * page
    for i in range(start + 12, start + page):
        b[i] ^= 0x5A
    os.remove(p)
    return bytes(b)

def main():
    proc = None
    if len(sys.argv) == 3:
        base, token = sys.argv[1], sys.argv[2]
    else:
        d = tempfile.mkdtemp()
        env = dict(os.environ, PLAYRO_CLOUD_DATA=d, PLAYRO_CLOUD_PORT="38088")
        here = os.path.dirname(os.path.abspath(__file__))
        token = subprocess.check_output([sys.executable, "-I", os.path.join(here, "playro_cloud.py"), "add-token", "t1"], env=env).decode().strip()
        proc = subprocess.Popen([sys.executable, "-I", os.path.join(here, "playro_cloud.py")], env=env)
        time.sleep(0.8)
        base = "http://127.0.0.1:38088"
    try:
        assert call(base, None, "GET", "/v1/health")[0] == 200
        assert call(base, "nope", "GET", "/v1/meta")[0] == 401
        m = j(call(base, token, "GET", "/v1/meta"))
        v0 = m["version"]
        # PUT needs the current version
        assert call(base, token, "PUT", "/v1/save", blob(1), {"If-Match": str(v0 + 5), "X-Device": "A"})[0] == 409
        assert call(base, token, "PUT", "/v1/save", b"junk", {"If-Match": str(v0), "X-Device": "A"})[0] == 400
        # d35: a save that fails its integrity check is refused
        r = call(base, token, "PUT", "/v1/save", corrupt_blob(), {"If-Match": str(v0), "X-Device": "A"})
        assert r[0] == 422, r[:2]
        assert j(call(base, token, "GET", "/v1/meta"))["version"] == v0
        r = call(base, token, "PUT", "/v1/save", blob(1), {"If-Match": str(v0), "X-Device": "A", "X-Sha256": hashlib.sha256(blob(1)).hexdigest()})
        assert r[0] == 200, r
        assert j(r)["version"] == v0 + 1
        r = call(base, token, "GET", "/v1/save")
        assert r[0] == 200 and r[1] == blob(1) and r[2].get("X-Version") == str(v0 + 1)
        # locks: A takes it, B is refused, B's PUT refused, B takes over, A's heartbeat refused
        assert call(base, token, "POST", "/v1/lock", json.dumps({"device": "A"}).encode())[0] == 200
        r = call(base, token, "POST", "/v1/lock", json.dumps({"device": "B"}).encode())
        assert r[0] == 423 and j(r)["meta"]["lock"]["device"] == "A" and j(r)["meta"]["lock"]["fresh"]
        assert call(base, token, "PUT", "/v1/save", blob(2), {"If-Match": str(v0 + 1), "X-Device": "B"})[0] == 423
        assert call(base, token, "POST", "/v1/lock", json.dumps({"device": "B", "takeover": True}).encode())[0] == 200
        assert call(base, token, "POST", "/v1/lock", json.dumps({"device": "A"}).encode())[0] == 423
        assert call(base, token, "PUT", "/v1/save", blob(2), {"If-Match": str(v0 + 1), "X-Device": "B"})[0] == 200
        # A's stale If-Match after B's upload
        assert call(base, token, "PUT", "/v1/save", blob(3), {"If-Match": str(v0 + 1), "X-Device": "A"})[0] in (409, 423)
        assert call(base, token, "DELETE", "/v1/lock?device=B")[0] == 200
        assert j(call(base, token, "GET", "/v1/meta"))["lock"] is None
        # versions and restore
        vs = j(call(base, token, "GET", "/v1/versions"))
        assert vs[0]["version"] == v0 + 2 and vs[1]["version"] == v0 + 1
        r = call(base, token, "POST", "/v1/restore", json.dumps({"version": v0 + 1, "device": "A"}).encode())
        assert r[0] == 200 and j(r)["version"] == v0 + 3
        assert call(base, token, "GET", "/v1/save")[1] == blob(1)
        assert call(base, token, "GET", f"/v1/save?version={v0 + 2}")[1] == blob(2)
        if proc:
            # only the last 20 kept
            v = j(call(base, token, "GET", "/v1/meta"))["version"]
            for i in range(25):
                assert call(base, token, "PUT", "/v1/save", blob(i % 200), {"If-Match": str(v + i), "X-Device": "A"})[0] == 200
            vs = j(call(base, token, "GET", "/v1/versions"))
            assert len(vs) == 20 and call(base, token, "GET", f"/v1/save?version={v}")[0] == 404
        print("ok")
    finally:
        if proc:
            proc.terminate()

main()
