# PlayRO cloud save server (optional)

One save per namespace, followed across the iPhone, the Mac, Windows, Linux, Android and the Deck
(ios/host/src/cloud_save.rs). It is off by default and never needed to play. No app carries a server address or a
token: each device keeps its own settings in `cloud.json` in its support folder, set under Settings › Gameplay ›
Cloud save.

## Run it

- `playro_cloud.py`: Python 3 standard library only. Listens on `127.0.0.1:3088` (`PLAYRO_CLOUD_HOST`,
  `PLAYRO_CLOUD_PORT`); data in `PLAYRO_CLOUD_DATA` (default `/var/lib/playro-cloud`).
- `playro-cloud.service`: a systemd unit for it (copy the script to `/opt/playro-cloud/`, make a system user
  `playro`). Put it behind HTTPS: a reverse proxy with a certificate, or a private-network HTTPS front (for example
  `tailscale serve --bg --https=3444 http://127.0.0.1:3088`). The apps speak HTTPS only.
- Data: `tokens.json` (sha256 of each token → namespace; tokens themselves are never kept), `<namespace>/meta.json`,
  `<namespace>/v/<n>.db` (the last 20 versions).

## Manage it

```sh
systemctl status playro-cloud            # running?  journalctl -u playro-cloud -f   (each upload is logged)
PLAYRO_CLOUD_DATA=/var/lib/playro-cloud python3 -I /opt/playro-cloud/playro_cloud.py list
PLAYRO_CLOUD_DATA=/var/lib/playro-cloud python3 -I /opt/playro-cloud/playro_cloud.py add-token NAMESPACE   # prints a new token
```

A token is revoked by deleting its line from `tokens.json`. Tokens never go in git (`.gitignore`: `cloud-save*.txt`,
`cloud.json`, `*token*.txt`); the server keeps only their hashes, so a lost token cannot be read back: make a new one.

## API (Authorization: Bearer TOKEN)

| | |
|---|---|
| `GET /v1/health` | no token |
| `GET /v1/meta` | version, sha256, size, updated_at, device, lock {device, heartbeat, fresh} |
| `GET /v1/save[?version=N]` | the save; ETag/X-Version, X-Sha256 |
| `PUT /v1/save` | If-Match: the version it replaces (0: none yet); X-Device; X-Sha256. 422 when the save fails `PRAGMA integrity_check` (d35; nothing stored). 409 + meta on a version mismatch, 423 + meta while another device holds a fresh lock (heartbeat within 10 minutes) |
| `POST /v1/lock` | {device, takeover}: 200, or 423 + meta |
| `DELETE /v1/lock?device=NAME` | lets NAME's lock go |
| `GET /v1/versions` | the last 20, newest first |
| `POST /v1/restore` | {version, device}: that version again, as a new version (devices then load it as newer) |

Rollback by hand: `curl -H "Authorization: Bearer $TOKEN" .../v1/versions`, then
`curl -X POST -H "Authorization: Bearer $TOKEN" -d '{"version": N, "device": "admin"}' .../v1/restore`.

`test_server.py` checks the API: alone it runs a local instance on a temp folder; `test_server.py URL TOKEN` checks a
deployed one (on its current version; use the test namespace).

## On a device

Settings › Gameplay › Cloud save: on, Server, Token, Device name, Sync now (with the last status). Or put
`cloud-save.txt` (lines `url=…`, `token=…`, optionally `device=…`; `cloud-save-phone.txt` works too) in the folder Export
uses (iPhone: Files › On My iPhone › PlayRO › nostalRE-saves; Deck and Mac: ~/nostalRE-saves); the next launch reads
it and renames it `.used`. Then turn Cloud save on.
