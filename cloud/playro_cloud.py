#!/usr/bin/env python3
"""PlayRO cloud save (d31): one save per namespace, followed across the iPhone, the Mac and the Deck.

Python 3 standard library only. Runs as the systemd unit playro-cloud (cloud/README.md), listening on 127.0.0.1
only; put an HTTPS reverse proxy (or a private-network HTTPS front such as `tailscale serve`) in front of it.

Data (DATA_DIR, default /var/lib/playro-cloud, the unit's StateDirectory):
  tokens.json                {"<sha256 of a token>": "<namespace>"}   (tokens themselves are never stored)
  <namespace>/meta.json      the current version, its sha256, size, when, from which device; the lock
  <namespace>/v/<version>.db the last KEEP versions (rollback)

API (all but /v1/health need "Authorization: Bearer <token>"; the token picks the namespace):
  GET    /v1/health                     "ok"
  GET    /v1/meta                       {version, sha256, size, updated_at, device, lock: {device, heartbeat, fresh}}
  GET    /v1/save[?version=N]           the save (ETag "<version>", X-Sha256)
  PUT    /v1/save                       body = the save; If-Match: <version it replaces> (0: none yet); X-Device;
                                        optional X-Sha256 checked; 422 when the save fails PRAGMA integrity_check
                                        (d35). 409 + meta when If-Match is not the current
                                        version, 423 + meta when another device holds a fresh lock
  POST   /v1/lock                       {"device": "...", "takeover": false}: 200 + meta, or 423 + meta (held)
  DELETE /v1/lock?device=NAME           releases it when NAME holds it
  GET    /v1/versions                   [{version, sha256, size, updated_at, device}, ...] newest first
  POST   /v1/restore                    {"version": N, "device": "..."}: that version again as a new version

Admin (on the server, as root):
  playro_cloud.py add-token NAMESPACE   prints a new token for NAMESPACE (only its hash is kept)
  playro_cloud.py list                  namespaces, their versions and locks
"""
import hashlib
import json
import os
import secrets
import shutil
import sqlite3
import sys
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

DATA_DIR = os.environ.get("PLAYRO_CLOUD_DATA", "/var/lib/playro-cloud")
HOST = os.environ.get("PLAYRO_CLOUD_HOST", "127.0.0.1")
PORT = int(os.environ.get("PLAYRO_CLOUD_PORT", "3088"))
KEEP = 20
LOCK_FRESH = 600  # seconds: a lock's heartbeat older than this is stale
MAX_BODY = 64 * 1024 * 1024
WRITE = threading.Lock()


def now():
    return int(time.time())


def ns_dir(ns):
    return os.path.join(DATA_DIR, ns)


def load_tokens():
    try:
        with open(os.path.join(DATA_DIR, "tokens.json")) as f:
            return json.load(f)
    except FileNotFoundError:
        return {}


def namespace_for(token):
    if not token:
        return None
    h = hashlib.sha256(token.encode()).hexdigest()
    ns = load_tokens().get(h)
    return ns if ns and ns.replace("-", "").replace("_", "").isalnum() else None


def read_meta(ns):
    try:
        with open(os.path.join(ns_dir(ns), "meta.json")) as f:
            return json.load(f)
    except FileNotFoundError:
        return {"version": 0, "sha256": None, "size": 0, "updated_at": None, "device": None, "lock": None, "history": []}


def write_meta(ns, meta):
    d = ns_dir(ns)
    os.makedirs(os.path.join(d, "v"), exist_ok=True)
    tmp = os.path.join(d, "meta.json.tmp")
    with open(tmp, "w") as f:
        json.dump(meta, f, indent=1)
        f.flush()
        os.fsync(f.fileno())
    os.replace(tmp, os.path.join(d, "meta.json"))


def public(meta):
    lock = meta.get("lock")
    if lock:
        lock = dict(lock, fresh=now() - lock.get("heartbeat", 0) < LOCK_FRESH)
    return {k: meta.get(k) for k in ("version", "sha256", "size", "updated_at", "device")} | {"lock": lock, "now": now()}


def integrity(blob):
    """d35: PRAGMA integrity_check of an uploaded save (a temp copy, read-only): None when ok, else the first complaint"""
    with tempfile.NamedTemporaryFile(suffix=".db", delete=False) as f:
        f.write(blob)
        path = f.name
    try:
        # read-write on the temp copy: a read-only open of a WAL-mode file without its -shm can fail
        con = sqlite3.connect(path)
        try:
            rows = con.execute("PRAGMA integrity_check").fetchall()
        finally:
            con.close()
        return None if rows == [("ok",)] else (rows[0][0] if rows else "no answer")
    except sqlite3.DatabaseError as e:
        return str(e)
    finally:
        for p in (path, path + "-wal", path + "-shm", path + "-journal"):
            if os.path.exists(p):
                os.remove(p)


def lock_blocks(meta, device):
    lock = meta.get("lock")
    return bool(lock and lock.get("device") != device and now() - lock.get("heartbeat", 0) < LOCK_FRESH)


def add_version(ns, meta, blob, device):
    """A new version from `blob`; the oldest beyond KEEP removed. Caller holds WRITE."""
    version = meta["version"] + 1
    d = os.path.join(ns_dir(ns), "v")
    os.makedirs(d, exist_ok=True)
    path = os.path.join(d, f"{version}.db")
    with open(path + ".tmp", "wb") as f:
        f.write(blob)
        f.flush()
        os.fsync(f.fileno())
    os.replace(path + ".tmp", path)
    entry = {"version": version, "sha256": hashlib.sha256(blob).hexdigest(), "size": len(blob), "updated_at": now(), "device": device}
    meta.update(entry)
    history = [entry] + [h for h in meta.get("history", []) if h["version"] != version]
    for old in history[KEEP:]:
        try:
            os.remove(os.path.join(d, f"{old['version']}.db"))
        except FileNotFoundError:
            pass
    meta["history"] = history[:KEEP]
    write_meta(ns, meta)
    return meta


class Handler(BaseHTTPRequestHandler):
    server_version = "PlayROCloud/1"

    def log_message(self, fmt, *args):
        sys.stderr.write("%s %s\n" % (self.address_string(), fmt % args))

    def reply(self, code, obj=None, body=None, headers=()):
        data = body if body is not None else json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/octet-stream" if body is not None else "application/json")
        self.send_header("Content-Length", str(len(data)))
        for k, v in headers:
            self.send_header(k, v)
        self.end_headers()
        if self.command != "HEAD":
            self.wfile.write(data)

    def auth(self):
        h = self.headers.get("Authorization", "")
        ns = namespace_for(h[7:].strip() if h.startswith("Bearer ") else "")
        if not ns:
            self.reply(401, {"error": "token"})
        return ns

    def body(self):
        n = int(self.headers.get("Content-Length") or 0)
        if n > MAX_BODY:
            raise ValueError("too large")
        return self.rfile.read(n) if n else b""

    def json_body(self):
        raw = self.body()
        return json.loads(raw) if raw else {}

    def do_GET(self):
        u = urlparse(self.path)
        if u.path == "/v1/health":
            return self.reply(200, {"ok": True, "now": now()})
        ns = self.auth()
        if not ns:
            return
        meta = read_meta(ns)
        if u.path == "/v1/meta":
            return self.reply(200, public(meta))
        if u.path == "/v1/versions":
            return self.reply(200, meta.get("history", []))
        if u.path == "/v1/save":
            q = parse_qs(u.query)
            version = int(q.get("version", [meta["version"]])[0])
            entry = next((h for h in meta.get("history", []) if h["version"] == version), None)
            if not version or not entry:
                return self.reply(404, {"error": "no such version", "meta": public(meta)})
            with open(os.path.join(ns_dir(ns), "v", f"{version}.db"), "rb") as f:
                blob = f.read()
            return self.reply(200, body=blob, headers=[("ETag", f'"{version}"'), ("X-Sha256", entry["sha256"]), ("X-Version", str(version))])
        self.reply(404, {"error": "not found"})

    def do_PUT(self):
        u = urlparse(self.path)
        ns = self.auth()
        if not ns:
            return
        if u.path != "/v1/save":
            return self.reply(404, {"error": "not found"})
        device = (self.headers.get("X-Device") or "?")[:40]
        try:
            expect = int((self.headers.get("If-Match") or "").strip('"'))
        except ValueError:
            return self.reply(428, {"error": "If-Match: <version> required"})
        blob = self.body()
        if not blob.startswith(b"SQLite format 3\x00"):
            return self.reply(400, {"error": "not an SQLite database"})
        want = self.headers.get("X-Sha256")
        if want and want != hashlib.sha256(blob).hexdigest():
            return self.reply(400, {"error": "sha256 mismatch"})
        bad = integrity(blob)
        if bad:
            self.log_message("%s: upload from %s refused: integrity_check: %s", ns, device, bad)
            return self.reply(422, {"error": "integrity", "detail": bad})
        with WRITE:
            meta = read_meta(ns)
            if meta["version"] != expect:
                return self.reply(409, {"error": "version", "meta": public(meta)})
            if lock_blocks(meta, device):
                return self.reply(423, {"error": "locked", "meta": public(meta)})
            meta = add_version(ns, meta, blob, device)
        self.log_message("%s: version %d from %s (%d bytes)", ns, meta["version"], device, len(blob))
        self.reply(200, public(meta))

    def do_POST(self):
        u = urlparse(self.path)
        ns = self.auth()
        if not ns:
            return
        try:
            req = self.json_body()
        except (ValueError, json.JSONDecodeError):
            return self.reply(400, {"error": "json"})
        device = str(req.get("device") or "?")[:40]
        with WRITE:
            meta = read_meta(ns)
            if u.path == "/v1/lock":
                if lock_blocks(meta, device) and not req.get("takeover"):
                    return self.reply(423, {"error": "locked", "meta": public(meta)})
                meta["lock"] = {"device": device, "heartbeat": now()}
                write_meta(ns, meta)
                return self.reply(200, public(meta))
            if u.path == "/v1/restore":
                version = int(req.get("version") or 0)
                entry = next((h for h in meta.get("history", []) if h["version"] == version), None)
                if not entry:
                    return self.reply(404, {"error": "no such version", "meta": public(meta)})
                with open(os.path.join(ns_dir(ns), "v", f"{version}.db"), "rb") as f:
                    blob = f.read()
                meta = add_version(ns, meta, blob, f"restore of {version} by {device}"[:40])
                self.log_message("%s: version %d restored as %d", ns, version, meta["version"])
                return self.reply(200, public(meta))
        self.reply(404, {"error": "not found"})

    def do_DELETE(self):
        u = urlparse(self.path)
        ns = self.auth()
        if not ns:
            return
        if u.path != "/v1/lock":
            return self.reply(404, {"error": "not found"})
        device = parse_qs(u.query).get("device", [""])[0]
        with WRITE:
            meta = read_meta(ns)
            if meta.get("lock") and meta["lock"].get("device") == device:
                meta["lock"] = None
                write_meta(ns, meta)
        self.reply(200, public(meta))


def add_token(ns):
    if not ns.replace("-", "").replace("_", "").isalnum():
        sys.exit("namespace: letters, digits, - and _")
    os.makedirs(DATA_DIR, exist_ok=True)
    token = secrets.token_urlsafe(32)
    tokens = load_tokens()
    tokens[hashlib.sha256(token.encode()).hexdigest()] = ns
    path = os.path.join(DATA_DIR, "tokens.json")
    with open(path + ".tmp", "w") as f:
        json.dump(tokens, f, indent=1)
    os.chmod(path + ".tmp", 0o600)
    os.replace(path + ".tmp", path)
    if os.geteuid() == 0:
        st = os.stat(DATA_DIR)
        os.chown(path, st.st_uid, st.st_gid)
    print(token)


def list_all():
    for ns in sorted(set(load_tokens().values())):
        m = read_meta(ns)
        print(f"{ns}: version {m['version']} from {m.get('device')} at {m.get('updated_at')}, "
              f"{len(m.get('history', []))} kept, lock {m.get('lock')}")


if __name__ == "__main__":
    if sys.argv[1:2] == ["add-token"] and len(sys.argv) == 3:
        add_token(sys.argv[2])
    elif sys.argv[1:2] == ["list"]:
        list_all()
    else:
        os.makedirs(DATA_DIR, exist_ok=True)
        ThreadingHTTPServer.daemon_threads = True
        print(f"playro-cloud on {HOST}:{PORT}, data {DATA_DIR}", flush=True)
        ThreadingHTTPServer((HOST, PORT), Handler).serve_forever()
