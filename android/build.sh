#!/usr/bin/env bash
# Builds PlayRO for Android (arm64, Android 12+): BUILDING.md "Android", docs/modern/and.md.
# Usage: android/build.sh [servers|host|package|all]   (default: all = servers host package)
#        android/build.sh gamedata [ZIP]   the shared game-data zip friends extract into Download (below)
#   servers  android/servers/build-servers.sh: libnostalre-{login,char,map,sqlite}.so + libc++_shared.so
#   host     cargo ndk build of android/host (libplayro.so: the servers in-process + nostalRE's client) against them
#   package  the APK: PlayROActivity (javac + d8), the manifest and icon (aapt2), lib/arm64-v8a/*.so (stripped),
#            assets/payload.tar (server data: conf/db/npc + ios/server-data + the empty ragnarok.db; hud/; english/;
#            extra-data/)
# Env: PLAYRO_BUILD (the build's name: the APK's file name and versionName; default "dev"), NOSTALRE_ANDROID_OUT
#      (default build/android), NOSTALRE_ANDROID_APK (the APK's path; default $OUT/PlayRO-<name>-android.apk),
#      NOSTALRE_ANDROID_HOST (the host crate's folder; default android/host), ANDROID_TARGET_SDK (default 34: the
#      cutout letterbox, see android/app/res/values/styles.xml), PLAYRO_ANDROID_KEYSTORE (default
#      ~/Library/Android/playro-keystore/playro.jks, made on first use; its password file beside it; never in git),
#      NOSTALRE_ANDROID_DEBUGGABLE=1 (android:debuggable, for adb run-as in tests; never for a friend's APK)
# The game files (data.grf, official_data.grf, BGM, System: 4.8 GB) cannot be in the APK (an APK must stay a 32-bit
# zip, under 4 GiB): `gamedata` makes (or finds cached) the shared game-data package, PlayRO-gamedata-g<N>.zip (gd:
# ios/scripts/build/gamedata.py; the same package as Windows': one PlayRO/ folder, stored, with DATA-VERSION) and
# hard-links it to ZIP. Extracted in Download it is Download/PlayRO, which the app reads (with All files access).
# By adb instead: android/push-game.sh.
set -euo pipefail
ANDROID_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$ANDROID_DIR/../ios/scripts/common.sh"
source "$ANDROID_DIR/env.sh"
BAT=""
case "$(uname -s)" in MINGW*|MSYS*|CYGWIN*) BAT=".bat" ;; esac
ANDROID_TARGET_SDK="${ANDROID_TARGET_SDK:-34}"
OUT="${NOSTALRE_ANDROID_OUT:-$BUILD/android}"
LIBS="${NOSTALRE_ANDROID_SERVERS:-$OUT/servers}/lib"
HOST_DIR="${NOSTALRE_ANDROID_HOST:-$ANDROID_DIR/host}"
CARGO_DIR="${NOSTALRE_ANDROID_CARGO:-$OUT/cargo}"
NAME="${PLAYRO_BUILD:-dev}"
APK="${NOSTALRE_ANDROID_APK:-$OUT/PlayRO-$NAME-android.apk}"
KEYSTORE="${PLAYRO_ANDROID_KEYSTORE:-$HOME/Library/Android/playro-keystore/playro.jks}"
PACKAGE=com.batteryshark.playro
step="${1:-all}"
mkdir -p "$OUT"

do_servers() {
	"$ANDROID_DIR/servers/build-servers.sh"
}

do_host() {
	[ -f "$LIBS/libnostalre-map.so" ] || { echo "android/build.sh servers first" >&2; exit 1; }
	command -v cargo-ndk >/dev/null || { echo "no cargo-ndk (cargo install cargo-ndk --locked): BUILDING.md" >&2; exit 1; }
	cd "$HOST_DIR"
	PLAYRO_BUILD="$NAME" NOSTALRE_SERVER_LIBS="$LIBS" CARGO_TARGET_DIR="$CARGO_DIR" \
		cargo ndk -t arm64-v8a -P "$ANDROID_API" build --release
	ls -la "$CARGO_DIR/aarch64-linux-android/release/libplayro.so"
}

# rAthena's data as ios/scripts/package.sh packs it (committed conf/db/npc + import/ from import-tmpl, an empty
# ragnarok.db from the schema), made once per server revision
server_data() {
	local data="$OUT/server-data" rev
	rev="$(git -C "$RATHENA" rev-parse HEAD 2>/dev/null || printf "%s\n" "nogit-local")"
	if [ "$(cat "$data/REVISION" 2>/dev/null)" != "$rev" ]; then
		echo "== server data for $rev"
		rm -rf "$data"
		mkdir -p "$data/stage"
		if git -C "$RATHENA" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
			git -C "$RATHENA" ls-files -z conf db npc | (cd "$RATHENA" && tar --null -T - -cf -) | tar -xf - -C "$data/stage"
		else
			for d in conf db npc; do
				[ -d "$RATHENA/$d" ] && cp -r "$RATHENA/$d" "$data/stage/"
			done
		fi
		for tmpl in "$data/stage/conf/import-tmpl" "$data/stage/conf/msg_conf/import-tmpl" "$data/stage/db/import-tmpl"; do
			[ -d "${tmpl%-tmpl}" ] || cp -r "$tmpl" "${tmpl%-tmpl}"
		done
		local sql="$RATHENA/sql-files"
		python3 -I "$RATHENA/tools/mysql2sqlite.py" \
			"$sql/main.sql" "$sql/logs.sql" "$sql/web.sql" "$sql/roulette_default_data.sql" \
			| sqlite3 -bail "$data/ragnarok.db" >/dev/null
		echo "tables: $(sqlite3 "$data/ragnarok.db" "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'")"
		echo "$rev" > "$data/REVISION"
	fi
}

# the payload the host unpacks into internal storage (android/host/src/payload.rs)
payload() {
	local p="$OUT/payload" data="$OUT/server-data"
	rm -rf "$p"
	mkdir -p "$p/server"
	local server="$p/server"
	cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$server/"
	cp "$data/ragnarok.db" "$server/ragnarok.db"
	# the bundle's server data (ios/server-data), as package.sh and mac/build.sh add it
	cp -R "$PROJECT/ios/server-data/npc/." "$server/npc/"
	cat "$PROJECT/ios/server-data/map_conf.append.txt" >> "$server/conf/import/map_conf.txt"
	cat "$PROJECT/ios/server-data/scripts_custom.append.txt" >> "$server/npc/scripts_custom.conf"
	cat "$PROJECT/ios/server-data/battle_conf.append.txt" >> "$server/conf/import/battle_conf.txt"
	cat "$PROJECT/ios/server-data/packet_conf.append.txt" >> "$server/conf/import/packet_conf.txt"
	cat "$PROJECT/ios/server-data/db/import/map_index.append.txt" >> "$server/db/import/map_index.txt"
	cp "$PROJECT/ios/server-data/db/import/map_cache.dat" "$server/db/import/map_cache.dat"
	for f in quest_db.yml achievement_db.yml item_db.yml; do
		if [ -f "$PROJECT/ios/server-data/db/import/$f" ]; then cp "$PROJECT/ios/server-data/db/import/$f" "$server/db/import/$f"; fi
	done
	# Android may end a background app without a word: the map server saves online characters every 60 s (as the
	# Deck and the Mac), besides the host's save when the app leaves the screen
	printf '// PlayRO Android (android/build.sh): save online characters every 60 s\nautosave_time: 60\n' \
		>> "$server/conf/import/map_conf.txt"
	# the iOS HUD's art (the client reads NOSTALRE_HUD_DIR)
	mkdir -p "$p/hud"
	cp "$IOS_DIR"/assets/hud/*.png "$p/hud/"
	# the English translation (ios/scripts/build-english.sh), as the Mac carries it: a friend's phone has no import
	local english="$BUILD/english/game-data/data"
	if [ -d "$english" ]; then
		mkdir -p "$p/english"
		cp -R "$english" "$p/english/data"
		echo "english: $(find "$p/english/data" -type f | wc -l | tr -d ' ') files"
	else
		echo "warning: no $english (ios/scripts/build-english.sh): the app shows the kRO data's Korean names" >&2
	fi
	copy_extra_data "$p"
	echo "payload: $(find "$p" -type f | wc -l | tr -d ' ') files, $(du -sh "$p" | cut -f1)"
}

keystore() {
	if [ ! -f "$KEYSTORE" ]; then
		mkdir -p "$(dirname "$KEYSTORE")"
		chmod 700 "$(dirname "$KEYSTORE")"
		local pass
		pass="$(openssl rand -hex 24)"
		printf '%s\n' "$pass" > "$KEYSTORE.pass"
		chmod 600 "$KEYSTORE.pass"
		"$JAVA_HOME/bin/keytool${EXE:-}" -genkeypair -keystore "$KEYSTORE" -storepass:file "$KEYSTORE.pass" \
			-alias playro -keyalg RSA -keysize 4096 -validity 36500 -dname "CN=PlayRO" >/dev/null 2>&1
		chmod 600 "$KEYSTORE"
		echo "keystore made: $KEYSTORE (password in $KEYSTORE.pass; keep both: an update must be signed by the same key)"
	fi
}

do_package() {
	local so="$CARGO_DIR/aarch64-linux-android/release/libplayro.so"
	[ -f "$so" ] || { echo "android/build.sh host first" >&2; exit 1; }
	server_data
	payload
	local work="$OUT/apk"
	rm -rf "$work"
	mkdir -p "$work/assets" "$work/lib/arm64-v8a" "$work/classes" "$work/res-flat"

	echo "== java (PlayROActivity)"
	"$JAVA_HOME/bin/javac${EXE:-}" --release 11 -g:none -nowarn -classpath "$ANDROID_JAR" -d "$work/classes" \
		"$ANDROID_DIR"/app/java/com/batteryshark/playro/*.java
	local jar_jar="$JAVA_HOME/bin/jar${EXE:-}"
	local java_exe="$JAVA_HOME/bin/java${EXE:-}"
	local d8_jar="$BUILD_TOOLS/lib/d8.jar"
	local tmp_jar="$work/classes.jar"
	rm -f "$tmp_jar"
	"$jar_jar" cf "$tmp_jar" -C "$work/classes" .
	local d8_lib="$ANDROID_JAR" d8_out="$work" d8_jar_arg="$d8_jar" d8_in_arg="$tmp_jar"
	if command -v cygpath >/dev/null 2>&1; then
		d8_lib="$(cygpath -m "$ANDROID_JAR")"
		d8_out="$(cygpath -m "$work")"
		d8_jar_arg="$(cygpath -m "$d8_jar")"
		d8_in_arg="$(cygpath -m "$tmp_jar")"
	fi
	"$java_exe" -cp "$d8_jar_arg" com.android.tools.r8.D8 --release --min-api "$ANDROID_API" --lib "$d8_lib" --output "$d8_out" "$d8_in_arg"
	rm -f "$tmp_jar"

	echo "== resources"
	local res="$work/res"
	cp -R "$ANDROID_DIR/app/res" "$res"
	# ic: the legacy launcher icon (the iOS app's) per density, and the adaptive icon (Android 8+): the Poring as the
	# foreground inside the 66 dp safe zone, the Prontera field as the background, 108 dp layers per density
	local icon="$OUT/icon-1024.png"
	if [ ! -f "$icon" ] || [ "$IOS_DIR/assets/app-icon-source.png" -nt "$icon" ]; then
		if command -v xcrun >/dev/null 2>&1; then
			xcrun swift "$IOS_DIR/scripts/upscale-icon.swift" "$IOS_DIR/assets/app-icon-source.png" "$icon" 1024
		else
			python3 - "$IOS_DIR/assets/app-icon-source.png" "$icon" 1024 <<'PYEOF'
import sys, struct, zlib
from pathlib import Path

src_path, dst_path, target_sz = Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])
dst_path.parent.mkdir(parents=True, exist_ok=True)
try:
    from PIL import Image
    im = Image.open(src_path).convert("RGBA").resize((target_sz, target_sz), Image.Resampling.LANCZOS)
    im.save(dst_path, "PNG")
    sys.exit(0)
except Exception:
    pass

def read_png_rgba(p):
    data = p.read_bytes()
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    pos = 8
    w = h = bit_depth = color_type = 0
    idat = bytearray()
    while pos + 12 <= len(data):
        length = struct.unpack(">I", data[pos:pos+4])[0]
        ctype = data[pos+4:pos+8]
        chunk = data[pos+8:pos+8+length]
        pos += 12 + length
        if ctype == b"IHDR":
            w, h, bit_depth, color_type, comp, filt, interlace = struct.unpack(">IIBBBBB", chunk)
            if bit_depth != 8 or interlace != 0:
                return None
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    if not w or not h:
        return None
    ch = {0: 1, 2: 3, 4: 2, 6: 4}.get(color_type)
    if not ch:
        return None
    raw = zlib.decompress(bytes(idat))
    stride = w * ch
    prev = bytearray(stride)
    out = bytearray(w * h * 4)
    idx = 0
    for y in range(h):
        ftype = raw[idx]; idx += 1
        row = bytearray(raw[idx:idx+stride]); idx += stride
        if ftype == 1:
            for i in range(ch, stride): row[i] = (row[i] + row[i-ch]) & 0xff
        elif ftype == 2:
            for i in range(stride): row[i] = (row[i] + prev[i]) & 0xff
        elif ftype == 3:
            for i in range(stride):
                a = row[i-ch] if i >= ch else 0
                row[i] = (row[i] + ((a + prev[i]) >> 1)) & 0xff
        elif ftype == 4:
            for i in range(stride):
                a = row[i-ch] if i >= ch else 0
                b = prev[i]
                c = prev[i-ch] if i >= ch else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                row[i] = (row[i] + pr) & 0xff
        prev = row
        for x in range(w):
            base = x * ch
            if color_type == 6:
                r, g, b, a = row[base], row[base+1], row[base+2], row[base+3]
            elif color_type == 2:
                r, g, b, a = row[base], row[base+1], row[base+2], 255
            elif color_type == 0:
                r = g = b = row[base]; a = 255
            else:
                r = g = b = row[base]; a = row[base+1]
            o = (y * w + x) * 4
            out[o:o+4] = bytes((r, g, b, a))
    return w, h, bytes(out)

parsed = read_png_rgba(src_path)
tw = th = target_sz
rgba = bytearray(tw * th * 4)
if parsed:
    sw, sh, sbuf = parsed
    for y in range(th):
        sy = min(sh - 1, (y * sh) // th)
        for x in range(tw):
            sx = min(sw - 1, (x * sw) // tw)
            si = (sy * sw + sx) * 4
            di = (y * tw + x) * 4
            rgba[di:di+4] = sbuf[si:si+4]
else:
    for i in range(0, len(rgba), 4):
        rgba[i:i+4] = b"\x40\x60\x90\xff"

raw_rows = bytearray()
for y in range(th):
    raw_rows.append(0)
    raw_rows.extend(rgba[y*tw*4:(y+1)*tw*4])

def png_chunk(ctype, payload):
    crc = zlib.crc32(ctype + payload) & 0xffffffff
    return struct.pack(">I", len(payload)) + ctype + payload + struct.pack(">I", crc)

ihdr = struct.pack(">IIBBBBB", tw, th, 8, 6, 0, 0, 0)
idat = zlib.compress(bytes(raw_rows), level=6)
dst_path.write_bytes(b"\x89PNG\r\n\x1a\n" + png_chunk(b"IHDR", ihdr) + png_chunk(b"IDAT", idat) + png_chunk(b"IEND", b""))
PYEOF
		fi
	fi
	for d in mdpi:48:108 hdpi:72:162 xhdpi:96:216 xxhdpi:144:324 xxxhdpi:192:432; do
		local dir="$res/mipmap-${d%%:*}" px="${d#*:}"
		mkdir -p "$dir"
		if command -v sips >/dev/null 2>&1; then
			sips -z "${px%%:*}" "${px%%:*}" "$icon" --out "$dir/ic_launcher.png" >/dev/null
			sips -z "${px##*:}" "${px##*:}" "$IOS_DIR/assets/app-icon-android-foreground.png" --out "$dir/ic_launcher_foreground.png" >/dev/null
			sips -z "${px##*:}" "${px##*:}" "$IOS_DIR/assets/app-icon-android-background.png" --out "$dir/ic_launcher_background.png" >/dev/null
		else
			python3 - "$icon" "$dir/ic_launcher.png" "${px%%:*}" \
				"$IOS_DIR/assets/app-icon-android-foreground.png" "$dir/ic_launcher_foreground.png" \
				"$IOS_DIR/assets/app-icon-android-background.png" "$dir/ic_launcher_background.png" "${px##*:}" <<'PYEOF'
import sys, struct, zlib
from pathlib import Path

jobs = [
    (Path(sys.argv[1]), Path(sys.argv[2]), int(sys.argv[3])),
    (Path(sys.argv[4]), Path(sys.argv[5]), int(sys.argv[8])),
    (Path(sys.argv[6]), Path(sys.argv[7]), int(sys.argv[8])),
]

def save_resized(src, dst, sz):
    dst.parent.mkdir(parents=True, exist_ok=True)
    try:
        from PIL import Image
        im = Image.open(src).convert("RGBA").resize((sz, sz), Image.Resampling.LANCZOS)
        im.save(dst, "PNG")
        return
    except Exception:
        pass
    data = src.read_bytes()
    pos = 8
    w = h = color_type = 0
    idat = bytearray()
    while pos + 12 <= len(data):
        length = struct.unpack(">I", data[pos:pos+4])[0]
        ctype = data[pos+4:pos+8]
        chunk = data[pos+8:pos+8+length]
        pos += 12 + length
        if ctype == b"IHDR":
            w, h, _, color_type, _, _, _ = struct.unpack(">IIBBBBB", chunk)
        elif ctype == b"IDAT":
            idat.extend(chunk)
        elif ctype == b"IEND":
            break
    ch = {0: 1, 2: 3, 4: 2, 6: 4}.get(color_type, 4)
    raw = zlib.decompress(bytes(idat))
    stride = w * ch
    prev = bytearray(stride)
    buf = bytearray(w * h * 4)
    idx = 0
    for y in range(h):
        ftype = raw[idx]; idx += 1
        row = bytearray(raw[idx:idx+stride]); idx += stride
        if ftype == 1:
            for i in range(ch, stride): row[i] = (row[i] + row[i-ch]) & 0xff
        elif ftype == 2:
            for i in range(stride): row[i] = (row[i] + prev[i]) & 0xff
        elif ftype == 3:
            for i in range(stride):
                a = row[i-ch] if i >= ch else 0
                row[i] = (row[i] + ((a + prev[i]) >> 1)) & 0xff
        elif ftype == 4:
            for i in range(stride):
                a = row[i-ch] if i >= ch else 0
                b = prev[i]
                c = prev[i-ch] if i >= ch else 0
                p = a + b - c
                pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                row[i] = (row[i] + pr) & 0xff
        prev = row
        for x in range(w):
            base = x * ch
            if color_type == 6:
                r, g, b, a = row[base], row[base+1], row[base+2], row[base+3]
            elif color_type == 2:
                r, g, b, a = row[base], row[base+1], row[base+2], 255
            elif color_type == 0:
                r = g = b = row[base]; a = 255
            else:
                r = g = b = row[base]; a = row[base+1]
            o = (y * w + x) * 4
            buf[o:o+4] = bytes((r, g, b, a))
    rows = bytearray()
    for y in range(sz):
        sy = min(h - 1, (y * h) // sz)
        rows.append(0)
        for x in range(sz):
            sx = min(w - 1, (x * w) // sz)
            si = (sy * w + sx) * 4
            rows.extend(buf[si:si+4])
    def chunk(t, p):
        return struct.pack(">I", len(p)) + t + p + struct.pack(">I", zlib.crc32(t + p) & 0xffffffff)
    ihdr = struct.pack(">IIBBBBB", sz, sz, 8, 6, 0, 0, 0)
    dst.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", ihdr) + chunk(b"IDAT", zlib.compress(bytes(rows), 6)) + chunk(b"IEND", b""))

for src, dst, sz in jobs:
    save_resized(src, dst, sz)
PYEOF
		fi
	done
	mkdir -p "$res/mipmap-anydpi-v26"
	cat > "$res/mipmap-anydpi-v26/ic_launcher.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@mipmap/ic_launcher_background" />
    <foreground android:drawable="@mipmap/ic_launcher_foreground" />
</adaptive-icon>
XML
	"$BUILD_TOOLS/aapt2${EXE:-}" compile --dir "$res" -o "$work/res-flat/res.zip"

	echo "== payload"
	tar -C "$OUT/payload" --no-xattrs --format ustar -cf "$work/assets/payload.tar" . 2>/dev/null \
		|| COPYFILE_DISABLE=1 tar -C "$OUT/payload" -cf "$work/assets/payload.tar" .
	local sha
	sha="$(sha256sum "$work/assets/payload.tar" | cut -c1-16)"
	printf '%s-%s\n' "$NAME" "$sha" > "$work/assets/payload.stamp"

	echo "== link"
	# versionCode: minutes since 2026-01-01 (rises with every build, so an update installs over the last one)
	local code=$(( ( $(date +%s) - 1767225600 ) / 60 ))
	# NOSTALRE_ANDROID_DEBUGGABLE=1: android:debuggable (adb run-as reads the app's internal files: tests only)
	local debuggable=()
	[ "${NOSTALRE_ANDROID_DEBUGGABLE:-}" = 1 ] && debuggable=(--debug-mode)
	"$BUILD_TOOLS/aapt2${EXE:-}" link -o "$work/unsigned.apk" -I "$ANDROID_JAR" \
		--manifest "$ANDROID_DIR/app/AndroidManifest.xml" \
		--min-sdk-version "$ANDROID_API" --target-sdk-version "$ANDROID_TARGET_SDK" \
		--version-code "$code" --version-name "$NAME" ${debuggable[@]+"${debuggable[@]}"} \
		-A "$work/assets" "$work/res-flat/res.zip"
	for f in libnostalre-login.so libnostalre-char.so libnostalre-map.so libnostalre-sqlite.so libc++_shared.so; do
		"${STRIP_ANDROID:-$NDK_BIN/llvm-strip}" --strip-unneeded -o "$work/lib/arm64-v8a/$f" "$LIBS/$f"
	done
	"${STRIP_ANDROID:-$NDK_BIN/llvm-strip}" --strip-unneeded -o "$work/lib/arm64-v8a/libplayro.so" "$so"
	python3 - "$work" <<'PYEOF'
import sys, zipfile
from pathlib import Path

work_dir = Path(sys.argv[1])
apk_path = work_dir / "unsigned.apk"
with zipfile.ZipFile(apk_path, "a", compression=zipfile.ZIP_DEFLATED) as zf:
    dex_file = work_dir / "classes.dex"
    if dex_file.is_file():
        zf.write(dex_file, "classes.dex")
    lib_dir = work_dir / "lib"
    if lib_dir.is_dir():
        for p in sorted(lib_dir.rglob("*")):
            if p.is_file():
                zf.write(p, p.relative_to(work_dir).as_posix())
PYEOF

	echo "== align + sign"
	keystore
	"$BUILD_TOOLS/zipalign${EXE:-}" -f -p 4 "$work/unsigned.apk" "$work/aligned.apk"
	mkdir -p "$(dirname "$APK")"
	local ks_arg="$KEYSTORE" ks_pass_arg="$KEYSTORE.pass" apk_arg="$APK" aligned_arg="$work/aligned.apk"
	if command -v cygpath >/dev/null 2>&1; then
		ks_arg="$(cygpath -m "$KEYSTORE")"
		ks_pass_arg="$(cygpath -m "$KEYSTORE.pass")"
		apk_arg="$(cygpath -m "$APK")"
		aligned_arg="$(cygpath -m "$work/aligned.apk")"
	fi
	"$BUILD_TOOLS/apksigner${BAT:-}" sign --ks "$ks_arg" --ks-pass "file:$ks_pass_arg" --ks-key-alias playro \
		--out "$apk_arg" "$aligned_arg"
	rm -f "$APK.idsig"
	rm -rf "$work/classes" "$work/res" "$work/res-flat" "$work/lib" "$work/unsigned.apk" "$work/aligned.apk"
	echo "versionCode $code, versionName $NAME, target-sdk $ANDROID_TARGET_SDK, min-sdk $ANDROID_API"
	ls -la "$APK"
	echo "apk sha256: $(sha256sum "$APK" | cut -d' ' -f1)"
	echo "Packaged: $APK"
}

do_gamedata() {
	python3 -I "$IOS_DIR/scripts/build/gamedata.py" make ${1:+"$1"}
}

case "$step" in
	servers) do_servers ;;
	host) do_host ;;
	package) do_package ;;
	all) do_servers; do_host; do_package ;;
	gamedata) do_gamedata "${2:-}" ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
