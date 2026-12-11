#!/usr/bin/env bash
# Builds PlayRO for Linux x86_64 (the Steam Deck, SteamOS 3, and Linux PCs) as one AppImage, on this Mac: every compile
# runs in Docker (linux/amd64 under Docker Desktop's emulation) on Ubuntu 20.04 (linux/Dockerfile), so the program
# needs glibc 2.31 at most. docs/modern/ai.md.
# Usage: linux/build.sh [image|servers|host|package|appimage|check|test|all]   (all = every step but test)
#   image     the build image playro-linux-build:<hash of linux/Dockerfile + the runtime pin> (made when missing)
#   servers   deck/servers/build-servers.sh in the image: libnostalre-{login,char,map,sqlite}.so
#   host      cargo build of linux/host (PlayRO) against them; a debug-stripped copy in build/linux/PlayRO
#   package   the AppDir ($NOSTALRE_LINUX_APPDIR, default build/linux/AppDir): AppRun, PlayRO.desktop, the icon,
#             usr/bin/PlayRO + usr/bin/hud/ (the iOS HUD's art), usr/lib/*.so, usr/share/playro/{server (conf/db/npc,
#             the empty ragnarok.db, ios/server-data, the Linux ports, loopback-only, 60 s autosave), english/data,
#             extra-data}. No game files (gd: PlayRO-gamedata-g<N>.zip is a download of its own)
#   appimage  $NOSTALRE_LINUX_APPIMAGE (default build/linux/PlayRO-x86_64.AppImage): AppImage's static type-2 runtime
#             + the AppDir as squashfs (zstd)
#   check     the AppImage's libraries: what PlayRO and the servers need beyond the AppImage, and the newest glibc
#             symbol (must be <= 2.31)
#   test      in an Arch Linux container (SteamOS is Arch): ldd of the extracted AppImage on a bare Arch, then the
#             AppImage itself (--appimage-extract-and-run, no FUSE in a container) in its server test
#             (NOSTALRE_SERVER_TEST=1: no window; game files found beside it, version checked, the three servers up,
#             a character made through them, saved and stopped); NOSTALRE_LINUX_GAME: the game folder to use
#             (default data/client)
# Caches: the Docker volume playro-linux-<hash of this checkout's path> (cargo registry, cargo target, the servers'
# cmake folder); build/linux (servers/lib, server-data, AppDir, the AppImage). NOSTALRE_LINUX_CLIENT: another
# client checkout (a worktree) mounted in place of client.
set -euo pipefail
LINUX_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$LINUX_DIR/../ios/scripts/common.sh"
OUT="$BUILD/linux"
APPDIR="${NOSTALRE_LINUX_APPDIR:-$OUT/AppDir}"
APPIMAGE="${NOSTALRE_LINUX_APPIMAGE:-$OUT/PlayRO-x86_64.AppImage}"
LIBS="$OUT/servers/lib"
CLIENT_SRC="${NOSTALRE_LINUX_CLIENT:-$CLIENT}"
VOLUME="${NOSTALRE_LINUX_VOLUME:-playro-linux-$(printf %s "$PROJECT" | shasum | cut -c1-8)}"
LOGIN_PORT=26900 CHAR_PORT=26121 MAP_PORT=25121   # as linux/host/src/main.rs (the Mac's and Windows')
# AppImage's static type-2 runtime (github.com/AppImage/type2-runtime), one release, checked by its sha256
RUNTIME_URL=https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
RUNTIME_SHA256=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
IMAGE="playro-linux-build:$(cat "$LINUX_DIR/Dockerfile" <(echo "$RUNTIME_SHA256") | shasum | cut -c1-12)"
TEST_IMAGE="playro-linux-test:$(cat "$LINUX_DIR/Dockerfile.test" | shasum | cut -c1-12)"
step="${1:-all}"
mkdir -p "$OUT"

in_box() {
	docker run --rm --platform linux/amd64 \
		-v "$PROJECT:/src" -v "$CLIENT_SRC:/src/client" -v "$VOLUME:/work" -v "$OUT:/out" \
		-e PLAYRO_BUILD="${PLAYRO_BUILD:-}" -e PLAYRO_CLIENT_SHA="${PLAYRO_CLIENT_SHA:-$(git -C "$CLIENT_SRC" rev-parse --short=7 HEAD 2>/dev/null || true)}" -w /src "$IMAGE" bash -c "set -euo pipefail; $1"
}

do_image() {
	command -v docker >/dev/null && docker info >/dev/null 2>&1 || { echo "linux/build.sh: no Docker" >&2; exit 1; }
	if ! docker image inspect "$IMAGE" >/dev/null 2>&1; then
		echo "== image $IMAGE"
		docker build --platform linux/amd64 --build-arg RUNTIME_URL="$RUNTIME_URL" --build-arg RUNTIME_SHA256="$RUNTIME_SHA256" \
			-t "$IMAGE" "$LINUX_DIR" -f "$LINUX_DIR/Dockerfile"
		# older images of this file
		docker images --format '{{.Repository}}:{{.Tag}}' | grep '^playro-linux-build:' | grep -vx "$IMAGE" | xargs -r docker rmi >/dev/null 2>&1 || true
	fi
	echo "image: $IMAGE"
}

do_servers() {
	do_image
	mkdir -p "$LIBS"
	in_box "/src/deck/servers/build-servers.sh /src /work/servers /out/servers/lib"
}

do_host() {
	do_image
	[ -f "$LIBS/libnostalre-map.so" ] || { echo "linux/build.sh servers first" >&2; exit 1; }
	in_box "cd /src/linux/host
export CARGO_HOME=/work/cargo-home CARGO_TARGET_DIR=/work/cargo NOSTALRE_SERVER_LIBS=/out/servers/lib
cargo build --release
# without the DWARF debug info the release profile keeps (debug = 1); the symbols stay for backtraces
strip --strip-debug -o /out/PlayRO /work/cargo/release/PlayRO
ls -la /out/PlayRO"
}

# rAthena's data as ios/scripts/package.sh packs it (committed conf/db/npc + import/ from import-tmpl, an empty
# ragnarok.db from the schema), once per server revision (as windows/build.sh)
server_data() {
	local data="$OUT/server-data" rev
	rev="$(git -C "$RATHENA" rev-parse HEAD)"
	if [ "$(cat "$data/REVISION" 2>/dev/null)" != "$rev" ]; then
		echo "== server data for $rev"
		rm -rf "$data"
		mkdir -p "$data/stage"
		git -C "$RATHENA" ls-files -z conf db npc | (cd "$RATHENA" && tar --null -T - -cf -) | tar -xf - -C "$data/stage"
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

do_package() {
	[ -f "$OUT/PlayRO" ] || { echo "linux/build.sh host first" >&2; exit 1; }
	server_data
	local data="$OUT/server-data"
	echo "== $APPDIR"
	rm -rf "$APPDIR"
	mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib" "$APPDIR/usr/share/playro"
	install -m 755 "$OUT/PlayRO" "$APPDIR/usr/bin/PlayRO"
	cp "$LIBS"/libnostalre-{login,char,map,sqlite}.so "$APPDIR/usr/lib/"
	local share="$APPDIR/usr/share/playro" server="$APPDIR/usr/share/playro/server"
	mkdir -p "$server"
	cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$server/"
	cp "$data/ragnarok.db" "$server/ragnarok.db"
	# the bundle's server data (ios/server-data), as package.sh, build-deck.sh, mac/build.sh and windows/build.sh
	cp -R "$PROJECT/ios/server-data/npc/" "$server/npc/"
	cat "$PROJECT/ios/server-data/map_conf.append.txt" >> "$server/conf/import/map_conf.txt"
	cat "$PROJECT/ios/server-data/scripts_custom.append.txt" >> "$server/npc/scripts_custom.conf"
	cat "$PROJECT/ios/server-data/battle_conf.append.txt" >> "$server/conf/import/battle_conf.txt"
	cat "$PROJECT/ios/server-data/packet_conf.append.txt" >> "$server/conf/import/packet_conf.txt"
	cat "$PROJECT/ios/server-data/db/import/map_index.append.txt" >> "$server/db/import/map_index.txt"
	cp "$PROJECT/ios/server-data/db/import/map_cache.dat" "$server/db/import/map_cache.dat"
	for f in quest_db.yml achievement_db.yml item_db.yml; do
		if [ -f "$PROJECT/ios/server-data/db/import/$f" ]; then cp "$PROJECT/ios/server-data/db/import/$f" "$server/db/import/$f"; fi
	done
	# Linux: the Mac's and Windows' ports (not 6900/6121/5121, which a Linux PC's own rAthena may hold), a 60 s
	# autosave (as the Deck build), every server on 127.0.0.1 only
	printf '// PlayRO Linux (linux/build.sh): its own port, loopback only\nlogin_port: %s\nbind_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" >> "$server/conf/import/login_conf.txt"
	printf '// PlayRO Linux (linux/build.sh): its own ports, loopback only\nlogin_port: %s\nchar_port: %s\nbind_ip: 127.0.0.1\nlogin_ip: 127.0.0.1\nchar_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" "$CHAR_PORT" >> "$server/conf/import/char_conf.txt"
	printf '// PlayRO Linux (linux/build.sh): its own ports, loopback only; save online characters every 60 s\nchar_port: %s\nmap_port: %s\nbind_ip: 127.0.0.1\nchar_ip: 127.0.0.1\nmap_ip: 127.0.0.1\nautosave_time: 60\n' \
		"$CHAR_PORT" "$MAP_PORT" >> "$server/conf/import/map_conf.txt"
	# the English translation (ios/scripts/build-english.sh), as the Mac's Resources/english and Windows' english\
	local english="$BUILD/english/game-data/data"
	if [ -d "$english" ]; then
		mkdir -p "$share/english"
		cp -R "$english" "$share/english/data"
		echo "english: $(find "$share/english/data" -type f | wc -l | tr -d ' ') files"
	else
		echo "warning: no $english (ios/scripts/build-english.sh): the game shows the kRO data's Korean names" >&2
	fi
	# the iOS HUD's art: the client reads it from hud/ beside its executable
	mkdir -p "$APPDIR/usr/bin/hud"
	cp "$IOS_DIR"/assets/hud/*.png "$APPDIR/usr/bin/hud/"
	echo "hud art: $(ls "$APPDIR/usr/bin/hud" | wc -l | tr -d ' ') files"
	# d48: the client's extra data (Classic Payon's maps)
	copy_extra_data "$share"
	echo "${PLAYRO_BUILD:-dev}" > "$share/BUILD"
	# the AppImage's own files: AppRun, the desktop entry and the icon (the iOS app's, 256 px)
	cat > "$APPDIR/AppRun" <<'EOF'
#!/bin/sh
# PlayRO's AppImage entry (linux/build.sh): the program knows the .AppImage's own path from $APPIMAGE (the runtime sets it)
HERE="$(dirname "$(readlink -f "$0")")"
exec "$HERE/usr/bin/PlayRO" "$@"
EOF
	chmod 755 "$APPDIR/AppRun"
	cat > "$APPDIR/PlayRO.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=PlayRO
Comment=Ragnarok Online, single player
Exec=PlayRO
Icon=playro
Categories=Game;RolePlaying;
Terminal=false
X-AppImage-Version=${PLAYRO_BUILD:-dev}
EOF
	sips -z 256 256 "$IOS_DIR/assets/app-icon-source.png" --out "$APPDIR/playro.png" >/dev/null
	cp "$APPDIR/playro.png" "$APPDIR/.DirIcon"
	du -sh "$APPDIR"
	echo "Packaged: $APPDIR"
}

do_appimage() {
	do_image
	[ -x "$APPDIR/AppRun" ] || { echo "linux/build.sh package first" >&2; exit 1; }
	local rel_appdir rel_out
	rel_appdir="$(cd "$APPDIR" && pwd)"; rel_out="$(cd "$(dirname "$APPIMAGE")" && pwd)"
	docker run --rm --platform linux/amd64 -v "$rel_appdir:/appdir:ro" -v "$rel_out:/dest" -v "$VOLUME:/work" "$IMAGE" bash -c "
set -euo pipefail
rm -f /work/PlayRO.squashfs
mksquashfs /appdir /work/PlayRO.squashfs -root-owned -noappend -comp zstd -Xcompression-level 19 -no-progress -quiet
cat /opt/runtime-x86_64 /work/PlayRO.squashfs > '/dest/$(basename "$APPIMAGE").part'
rm -f /work/PlayRO.squashfs
chmod 755 '/dest/$(basename "$APPIMAGE").part'"
	mv "$APPIMAGE.part" "$APPIMAGE"
	ls -la "$APPIMAGE"
	echo "sha256: $(shasum -a 256 "$APPIMAGE" | cut -d' ' -f1)"
}

# what the program and the servers need from the machine (all of it is on SteamOS and any desktop Linux), and no
# glibc symbol newer than the build image's 2.31
do_check() {
	do_image
	local rel_appdir
	rel_appdir="$(cd "$APPDIR" && pwd)"
	docker run --rm --platform linux/amd64 -v "$rel_appdir:/appdir:ro" "$IMAGE" bash -c '
set -euo pipefail
cd /appdir/usr
needed=$(for f in bin/PlayRO lib/*.so; do objdump -p "$f" | sed -n "s/^ *NEEDED *//p"; done | sort -u | grep -v "^libnostalre-")
echo "needed from the machine: $(echo $needed)"
allowed="^(libc\.so\.6|libm\.so\.6|libdl\.so\.2|libpthread\.so\.0|librt\.so\.1|libgcc_s\.so\.1|libstdc\+\+\.so\.6|libz\.so\.1|libasound\.so\.2|libudev\.so\.1|ld-linux-x86-64\.so\.2)$"
bad=$(echo "$needed" | grep -vE "$allowed" || true)
[ -z "$bad" ] || { echo "not on every SteamOS / desktop Linux: $bad" >&2; exit 1; }
newest=$(for f in bin/PlayRO lib/*.so; do objdump -T "$f"; done | grep -o "GLIBC_[0-9.]*" | sort -uV | tail -1)
echo "newest glibc symbol: $newest"
[ "$(printf "%s\nGLIBC_2.31\n" "$newest" | sort -V | tail -1)" = GLIBC_2.31 ] || { echo "needs a glibc newer than 2.31" >&2; exit 1; }
newest_cxx=$(for f in bin/PlayRO lib/*.so; do objdump -T "$f"; done | grep -o "GLIBCXX_[0-9.]*" | sort -uV | tail -1)
echo "newest libstdc++ symbol: $newest_cxx"
LD_LIBRARY_PATH=/appdir/usr/lib ldd bin/PlayRO | grep -i "not found" && exit 1 || true
echo "check: ok"'
}

do_test() {
	command -v docker >/dev/null && docker info >/dev/null 2>&1 || { echo "linux/build.sh: no Docker" >&2; exit 1; }
	[ -x "$APPIMAGE" ] || { echo "linux/build.sh appimage first" >&2; exit 1; }
	if ! docker image inspect "$TEST_IMAGE" >/dev/null 2>&1; then
		docker build --platform linux/amd64 -t "$TEST_IMAGE" -f "$LINUX_DIR/Dockerfile.test" "$LINUX_DIR"
		docker images --format '{{.Repository}}:{{.Tag}}' | grep '^playro-linux-test:' | grep -vx "$TEST_IMAGE" | xargs -r docker rmi >/dev/null 2>&1 || true
	fi
	# the game files read-only at /game (+ /official_data.grf), linked into ~/Games/PlayRO in the container
	local game official mounts=()
	if [ -n "${NOSTALRE_LINUX_GAME:-}" ]; then
		game="$(cd "$NOSTALRE_LINUX_GAME" && pwd -P)"
		mounts=(-v "$game:/game:ro")
	else
		game="$(cd "$GAME_SRC" && pwd -P)"
		official="$(cd "$(dirname "$OFFICIAL_GRF")" && pwd -P)/$(basename "$OFFICIAL_GRF")"
		mounts=(-v "$game:/game:ro")
		[ -f "$game/official_data.grf" ] || mounts+=(-v "$official:/official_data.grf:ro")
	fi
	local dir
	dir="$(cd "$(dirname "$APPIMAGE")" && pwd -P)"
	# the AppImage in ~/Games beside the PlayRO folder (as a player extracts the game-data zip next to it). A copy with
	# AppImage's magic ("AI" 2 in the ELF header's padding, bytes 8-10) zeroed: Docker Desktop's emulation (binfmt)
	# only takes an x86-64 ELF whose padding is zero and refuses the real file ("Exec format error"); a real x86-64
	# kernel never looks there. The rest of the file, the runtime and the squashfs, is the one shipped.
	docker run --rm --platform linux/amd64 -v "$dir/$(basename "$APPIMAGE"):/shipped.AppImage:ro" "${mounts[@]}" \
		-e HOME=/home/deck -e NOSTALRE_DATA_NEEDED="${NOSTALRE_DATA_NEEDED:-}" "$TEST_IMAGE" bash -c '
set -euo pipefail
mkdir -p /home/deck/Games/PlayRO
for f in /game/* /official_data.grf; do [ -e "$f" ] && ln -sf "$f" /home/deck/Games/PlayRO/; done
cp /shipped.AppImage /home/deck/Games/PlayRO.AppImage
printf "\0\0\0" | dd of=/home/deck/Games/PlayRO.AppImage bs=1 seek=8 conv=notrunc status=none
echo "AppImage header: $(head -c 11 /home/deck/Games/PlayRO.AppImage | od -An -tx1) (shipped: $(head -c 11 /shipped.AppImage | od -An -tx1))"
cd /tmp
echo "== --appimage-extract"
/home/deck/Games/PlayRO.AppImage --appimage-extract >/dev/null
ls squashfs-root squashfs-root/usr/bin squashfs-root/usr/lib squashfs-root/usr/share/playro
echo "== ldd on Arch (alsa-lib installed: SteamOS has it)"
ldd squashfs-root/usr/bin/PlayRO | sed "s/ (0x.*//"
! ldd squashfs-root/usr/bin/PlayRO | grep -q "not found"
echo "== the AppImage: server test"
cd /home/deck
NOSTALRE_SERVER_TEST=1 APPIMAGE_EXTRACT_AND_RUN=1 timeout 900 /home/deck/Games/PlayRO.AppImage || echo "exit status $?"
log=/home/deck/.local/share/nostalRE/logs/client.log
grep -E "PlayRO Linux host|game files|data g|server test|listens|ready|too old|needs" "$log" || true
grep -q "server test: PASS" "$log"'
}

case "$step" in
	image) do_image ;;
	servers) do_servers ;;
	host) do_host ;;
	package) do_package ;;
	appimage) do_appimage ;;
	check) do_check ;;
	test) do_test ;;
	all) do_servers; do_host; do_package; do_appimage; do_check ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
