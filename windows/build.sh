#!/usr/bin/env bash
# Builds PlayRO for Windows x86_64 on this Mac (cross-compiled with Homebrew's mingw-w64): docs/modern/win.md.
# Usage: windows/build.sh [servers|host|package|zip|all]   (default: all = servers host package zip)
#   servers  windows/servers/build-servers.sh: libnostalre-{login,char,map,sqlite}.dll (+ import libraries)
#   host     cargo build of windows/host (PlayRO.exe, x86_64-pc-windows-gnu) against those DLLs, with the icon and
#            version info (windres)
#   package  the folder a friend gets ($NOSTALRE_WIN_OUT, default build/windows/PlayRO): PlayRO.exe, the DLLs,
#            server/ (conf/db/npc, the empty ragnarok.db, ios/server-data, Windows' ports, loopback-only binding and
#            autosave), hud/ (the iOS HUD's art), english/data, extra-data/, README.txt. gd: no game files (the
#            shared PlayRO-gamedata-g<N>.zip, ios/scripts/build/gamedata.py, is a download of its own)
#   zip      $NOSTALRE_WIN_ZIP (default build/windows/PlayRO-windows.zip): that folder as one top-level PlayRO\
#            folder (ZIP64; the archives and music stored, the rest deflated)
# Needs: brew install mingw-w64 cmake; the x86_64-pc-windows-gnu Rust target (windows/host/rust-toolchain.toml).
# Intermediates: build/windows (servers/, cargo/, server-data/, res/).
set -euo pipefail
WIN_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$WIN_DIR/../ios/scripts/common.sh"
OUT="$BUILD/windows"
PKG="${NOSTALRE_WIN_OUT:-$OUT/PlayRO}"
ZIP="${NOSTALRE_WIN_ZIP:-$OUT/PlayRO-windows.zip}"
LIBS="$OUT/servers/lib"
TRIPLE=x86_64-pc-windows-gnu
T=x86_64-w64-mingw32
LOGIN_PORT=26900 CHAR_PORT=26121 MAP_PORT=25121   # as windows/host/src/main.rs (and the Mac's)
step="${1:-all}"
mkdir -p "$OUT"

do_servers() {
	"$WIN_DIR/servers/build-servers.sh"
}

# the icon (the iOS app's, as the Mac's .icns) and the version block Explorer and Task Manager show, as a COFF object
do_res() {
	local res="$OUT/res"
	mkdir -p "$res"
	if [ ! -f "$res/PlayRO.ico" ] || [ "$IOS_DIR/assets/app-icon-source.png" -nt "$res/PlayRO.ico" ]; then
		xcrun swift "$IOS_DIR/scripts/upscale-icon.swift" "$IOS_DIR/assets/app-icon-source.png" "$res/icon-1024.png" 1024
		for size in 16 24 32 48 64 128 256; do
			sips -z "$size" "$size" "$res/icon-1024.png" --out "$res/icon-$size.png" >/dev/null
		done
		# an .ico of PNG images (Windows Vista and later read PNG entries)
		python3 -I - "$res" <<'EOF'
import struct, sys, os
d = sys.argv[1]
sizes = [16, 24, 32, 48, 64, 128, 256]
pngs = [open(os.path.join(d, f'icon-{s}.png'), 'rb').read() for s in sizes]
head = struct.pack('<HHH', 0, 1, len(sizes))
off = 6 + 16 * len(sizes)
dirs = b''
for s, p in zip(sizes, pngs):
    dirs += struct.pack('<BBBBHHII', s % 256, s % 256, 0, 0, 1, 32, len(p), off)
    off += len(p)
open(os.path.join(d, 'PlayRO.ico'), 'wb').write(head + dirs + b''.join(pngs))
EOF
	fi
	cat > "$res/PlayRO.rc" <<EOF
1 ICON "PlayRO.ico"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "PlayRO"
      VALUE "FileDescription", "PlayRO"
      VALUE "FileVersion", "${PLAYRO_BUILD:-dev}"
      VALUE "InternalName", "PlayRO"
      VALUE "LegalCopyright", "nostalRE (Apache 2.0), rAthena (GPLv3)"
      VALUE "OriginalFilename", "PlayRO.exe"
      VALUE "ProductName", "PlayRO"
      VALUE "ProductVersion", "${PLAYRO_BUILD:-dev}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
EOF
	(cd "$res" && $T-windres -O coff -i PlayRO.rc -o PlayRO.res.o)
}

do_host() {
	[ -f "$LIBS/libnostalre-map.dll.a" ] || { echo "windows/build.sh servers first" >&2; exit 1; }
	command -v $T-gcc >/dev/null || { echo "no $T-gcc: brew install mingw-w64" >&2; exit 1; }
	do_res
	cd "$WIN_DIR/host"
	# the linker and the C compilers for the crates that build C (ring, ...): MinGW-w64's
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=$T-gcc \
	CC_x86_64_pc_windows_gnu=$T-gcc CXX_x86_64_pc_windows_gnu=$T-g++ AR_x86_64_pc_windows_gnu=$T-ar \
	NOSTALRE_SERVER_LIBS="$LIBS" NOSTALRE_WIN_RES="$OUT/res/PlayRO.res.o" CARGO_TARGET_DIR="$OUT/cargo" \
		cargo build --release --target $TRIPLE
	ls -la "$OUT/cargo/$TRIPLE/release/PlayRO.exe"
}

# rAthena's data as ios/scripts/package.sh packs it (committed conf/db/npc + import/ from import-tmpl, an empty
# ragnarok.db from the schema), made once per server revision (mac/build.sh's server_data)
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
	local exe="$OUT/cargo/$TRIPLE/release/PlayRO.exe"
	[ -f "$exe" ] || { echo "windows/build.sh host first" >&2; exit 1; }
	server_data
	local data="$OUT/server-data"
	echo "== $PKG"
	rm -rf "$PKG"
	mkdir -p "$PKG/server"
	# without the DWARF debug info cargo's profile keeps (debug = 1: 350 MB); the symbols stay for backtraces
	$T-strip --strip-debug -o "$PKG/PlayRO.exe" "$exe"
	cp "$LIBS"/libnostalre-{login,char,map,sqlite}.dll "$PKG/"
	local server="$PKG/server"
	cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$server/"
	cp "$data/ragnarok.db" "$server/ragnarok.db"
	# the bundle's server data (ios/server-data), as package.sh, build-deck.sh and mac/build.sh add it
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
	# Windows: the Mac's ports, a 60 s autosave, and every server on 127.0.0.1 only: a listener on the loopback never
	# raises Windows Firewall's "allow access" prompt, and nothing outside the PC can reach the servers
	printf '// PlayRO Windows (windows/build.sh): its own port, loopback only\nlogin_port: %s\nbind_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" >> "$server/conf/import/login_conf.txt"
	printf '// PlayRO Windows (windows/build.sh): its own ports, loopback only\nlogin_port: %s\nchar_port: %s\nbind_ip: 127.0.0.1\nlogin_ip: 127.0.0.1\nchar_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" "$CHAR_PORT" >> "$server/conf/import/char_conf.txt"
	printf '// PlayRO Windows (windows/build.sh): its own ports, loopback only; save online characters every 60 s\nchar_port: %s\nmap_port: %s\nbind_ip: 127.0.0.1\nchar_ip: 127.0.0.1\nmap_ip: 127.0.0.1\nautosave_time: 60\n' \
		"$CHAR_PORT" "$MAP_PORT" >> "$server/conf/import/map_conf.txt"
	# the English translation (ios/scripts/build-english.sh), the loose data/ files the Mac carries in Resources/english
	local english="$BUILD/english/game-data/data"
	if [ -d "$english" ]; then
		mkdir -p "$PKG/english"
		cp -R "$english" "$PKG/english/data"
		echo "english: $(find "$PKG/english/data" -type f | wc -l | tr -d ' ') files"
	else
		echo "warning: no $english (ios/scripts/build-english.sh): the game shows the kRO data's Korean names" >&2
	fi
	# the iOS HUD's art: the client reads it from hud\ beside its executable
	mkdir -p "$PKG/hud"
	cp "$IOS_DIR"/assets/hud/*.png "$PKG/hud/"
	echo "hud art: $(ls "$PKG/hud" | wc -l | tr -d ' ') files"
	# d48: the client's extra data (Classic Payon's maps), linked by the host after the game's and the English files
	copy_extra_data "$PKG"
	cat > "$PKG/README.txt" <<EOF
PlayRO ${PLAYRO_BUILD:-} for Windows (64-bit Windows 10 or 11)

Double-click PlayRO.exe. Keep it in this folder: it needs the files beside it.

- Game files: the separate download PlayRO-gamedata-g<N>.zip (about 4.8 GB, once). Extract it into the same folder
  you extracted this app into (both make one PlayRO folder), or anywhere: PlayRO asks for the folder once.
- Updating: extract the new app zip over this folder (replace the files). The game files and your save stay.

- First start: Windows SmartScreen may say "Windows protected your PC" (the program is not code-signed).
  Click "More info", then "Run anyway".
- Controls: mouse (the left button works like a finger on the phone), keyboard, or an Xbox controller
  (any controller in XInput mode). Settings > Display > Full screen for full screen.
- Your save: %APPDATA%\\nostalRE\\save\\ragnarok.db. Settings > Gameplay > Save data exports a copy to
  %USERPROFILE%\\nostalRE-saves. Logs (for bug reports): %APPDATA%\\nostalRE\\logs.
- Everything runs on this PC: the game's server is inside PlayRO.exe and only listens on 127.0.0.1.
EOF
	# no runtime DLL a friend's PC may lack: only Windows' own and the UCRT (Windows 10+), and our four
	local bad
	bad="$($T-objdump -p "$PKG/PlayRO.exe" "$PKG"/*.dll | sed -n 's/.*DLL Name: //p' | sort -u \
		| grep -viE '^(kernel32|user32|gdi32|advapi32|shell32|ole32|oleaut32|ws2_32|winmm|mswsock|bcrypt|bcryptprimitives|ntdll|userenv|imm32|dwmapi|uxtheme|comctl32|comdlg32|setupapi|hid|xinput1_4|dxgi|d3d12|d3dcompiler_47|opengl32|cfgmgr32|powrprof|version|crypt32|secur32|ncrypt|shlwapi|propsys|dbghelp|synchronization|combase|rpcrt4|api-ms-win-.*|libnostalre-(login|char|map|sqlite))\.dll$' || true)"
	if [ -n "$bad" ]; then
		echo "PlayRO.exe or a DLL imports a DLL Windows does not have and the package does not carry: $bad" >&2
		exit 1
	fi
	echo "imports: $($T-objdump -p "$PKG/PlayRO.exe" | sed -n 's/.*DLL Name: //p' | sort -u | tr '\n' ' ')"
	du -sh "$PKG"
	echo "exe sha256: $(shasum -a 256 "$PKG/PlayRO.exe" | cut -d' ' -f1)"
	echo "Packaged: $PKG"
}

do_zip() {
	[ -f "$PKG/PlayRO.exe" ] || { echo "windows/build.sh package first" >&2; exit 1; }
	python3 -I "$WIN_DIR/make-zip.py" "$PKG" "$ZIP" PlayRO
}

case "$step" in
	servers) do_servers ;;
	host) do_host ;;
	package) do_package ;;
	zip) do_zip ;;
	all) do_servers; do_host; do_package; do_zip ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
