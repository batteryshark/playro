#!/usr/bin/env bash
# Builds PlayRO.app for macOS (Apple Silicon): mac/README.md.
# Usage: mac/build.sh [servers|host|package|install|game|all]   (default: all = servers host package)
#   servers  mac/servers/build-servers.sh: libnostalre-{login,char,map,sqlite}.dylib
#   host     cargo build of mac/host (the PlayRO executable) against those dylibs
#   package  build/mac/PlayRO.app: the executable, Frameworks/*.dylib, Resources/server (conf/db/npc, the empty
#            ragnarok.db, ios/server-data, the Mac's ports and autosave), MacOS/hud (the iOS HUD's art), the icon,
#            Info.plist; signed ad hoc (NOSTALRE_MAC_SIGN="<identity>" signs with a keychain identity instead)
#   install  copies PlayRO.app to ~/Applications (NOSTALRE_MAC_INSTALL: another folder). Run it from there: an app
#            started by Finder that reads its files inside a TCC-guarded folder (~/Downloads, ~/Documents) gets a
#            macOS "access files" prompt
#   game     ~/Library/Application Support/nostalRE/game: APFS clones (no space used; the originals only read) of the
#            kRO client folder (NOSTALRE_GAME_SRC, default the project's data/client; official_data.grf from its
#            parent). The app does the same on its first launch when the folder is empty.
# Intermediates: build/mac (servers/, cargo/, server-data/, icon/). Output: build/mac/PlayRO.app
set -euo pipefail
MAC_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$MAC_DIR/../ios/scripts/common.sh"
OUT="$BUILD/mac"
APP="${NOSTALRE_MAC_APP_OUT:-$OUT/PlayRO.app}"
LIBS="$OUT/servers/lib"
MAC_MIN="${MAC_MIN:-13.0}"
BUNDLE_ID_MAC="${PLAYRO_MAC_BUNDLE_ID:-io.github.siklyde.nostalre.playro-mac}"
LOGIN_PORT=26900 CHAR_PORT=26121 MAP_PORT=25121   # as mac/host/src/main.rs
step="${1:-all}"
mkdir -p "$OUT"

do_servers() {
	MAC_MIN="$MAC_MIN" "$MAC_DIR/servers/build-servers.sh"
}

do_host() {
	[ -f "$LIBS/libnostalre-map.dylib" ] || { echo "mac/build.sh servers first" >&2; exit 1; }
	cd "$MAC_DIR/host"
	# PLAYRO_GAME_SRC: the app's built-in default for its first-launch game copy (the project's data/client)
	PLAYRO_GAME_SRC="$GAME_SRC" \
	NOSTALRE_SERVER_LIBS="$LIBS" CARGO_TARGET_DIR="$OUT/cargo" MACOSX_DEPLOYMENT_TARGET="$MAC_MIN" \
		cargo build --release --target aarch64-apple-darwin
	ls -la "$OUT/cargo/aarch64-apple-darwin/release/PlayRO"
}

# rAthena's data as ios/scripts/package.sh packs it (committed conf/db/npc + import/ from import-tmpl, an empty
# ragnarok.db from the schema), made once per server revision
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
	local exe="$OUT/cargo/aarch64-apple-darwin/release/PlayRO"
	[ -x "$exe" ] || { echo "mac/build.sh host first" >&2; exit 1; }
	server_data
	local data="$OUT/server-data"
	echo "== $APP"
	rm -rf "$APP"
	mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Frameworks" "$APP/Contents/Resources/server"
	cp "$exe" "$APP/Contents/MacOS/PlayRO"
	cp "$LIBS"/libnostalre-{login,char,map,sqlite}.dylib "$APP/Contents/Frameworks/"
	local server="$APP/Contents/Resources/server"
	cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$server/"
	cp "$data/ragnarok.db" "$server/ragnarok.db"
	# the bundle's server data (ios/server-data), as package.sh and build-deck.sh add it
	cp -R "$PROJECT/ios/server-data/npc/" "$server/npc/"
	cat "$PROJECT/ios/server-data/map_conf.append.txt" >> "$server/conf/import/map_conf.txt"
	cat "$PROJECT/ios/server-data/scripts_custom.append.txt" >> "$server/npc/scripts_custom.conf"
	cat "$PROJECT/ios/server-data/battle_conf.append.txt" >> "$server/conf/import/battle_conf.txt"
	cat "$PROJECT/ios/server-data/packet_conf.append.txt" >> "$server/conf/import/packet_conf.txt"
	# d48: Classic Payon's map ids and cells, as package.sh
	cat "$PROJECT/ios/server-data/db/import/map_index.append.txt" >> "$server/db/import/map_index.txt"
	cp "$PROJECT/ios/server-data/db/import/map_cache.dat" "$server/db/import/map_cache.dat"
	# d50: quest ids our scripts add (the Satan Morroc story), read after db/re/quest_db.yml
	if [ -f "$PROJECT/ios/server-data/db/import/quest_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/quest_db.yml" "$server/db/import/quest_db.yml"; fi
	# mF: PlayRO's achievements (900000+, ios/scripts/playro-achievements.py), read after db/re/achievement_db.yml
	if [ -f "$PROJECT/ios/server-data/db/import/achievement_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/achievement_db.yml" "$server/db/import/achievement_db.yml"; fi
	# ws: the Wing Smith's wings with bonuses (Id + the fields changed), read after db/re/item_db_*.yml
	if [ -f "$PROJECT/ios/server-data/db/import/item_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/item_db.yml" "$server/db/import/item_db.yml"; fi
	# the Mac: its own ports (an iOS simulator app on this Mac holds 6900/6121/5121) and a 60 s autosave (as the Deck)
	printf '// PlayRO Mac (mac/build.sh): its own port\nlogin_port: %s\n' "$LOGIN_PORT" >> "$server/conf/import/login_conf.txt"
	printf '// PlayRO Mac (mac/build.sh): its own ports\nlogin_port: %s\nchar_port: %s\n' "$LOGIN_PORT" "$CHAR_PORT" \
		>> "$server/conf/import/char_conf.txt"
	printf '// PlayRO Mac (mac/build.sh): its own ports; save online characters every 60 s\nchar_port: %s\nmap_port: %s\nautosave_time: 60\n' \
		"$CHAR_PORT" "$MAP_PORT" >> "$server/conf/import/map_conf.txt"
	# the English translation (ios/scripts/build-english.sh: ROenglishRE through upstream's import-english.py), the
	# loose data/ files iOS and the Deck put in their game folder; the host links them after the game folder's own
	local english="$BUILD/english/game-data/data"
	if [ -d "$english" ]; then
		mkdir -p "$APP/Contents/Resources/english"
		cp -R "$english" "$APP/Contents/Resources/english/data"
		echo "english: $(find "$APP/Contents/Resources/english/data" -type f | wc -l | tr -d ' ') files"
	else
		echo "warning: no $english (ios/scripts/build-english.sh): the app shows the kRO data's Korean names" >&2
	fi
	# the iOS HUD's art: the client reads it from hud/ beside its executable
	mkdir -p "$APP/Contents/Resources/hud"
	cp "$IOS_DIR"/assets/hud/*.png "$APP/Contents/Resources/hud/"
	ln -s ../Resources/hud "$APP/Contents/MacOS/hud"
	echo "hud art: $(ls "$APP/Contents/Resources/hud" | wc -l | tr -d ' ') files"
	# d48: the client's extra data (ios/assets/extra-data: Classic Payon's maps), linked by the host after the
	# game folder's loose files and the English ones
	copy_extra_data "$APP/Contents/Resources"

	# the icon: the iOS app's (ios/assets/app-icon-source.png, 1024x1024), as an .icns
	local icons="$OUT/icon"
	rm -rf "$icons" && mkdir -p "$icons/PlayRO.iconset"
	xcrun swift "$IOS_DIR/scripts/upscale-icon.swift" "$IOS_DIR/assets/app-icon-source.png" "$icons/icon-1024.png" 1024
	for size in 16 32 128 256 512; do
		sips -z "$size" "$size" "$icons/icon-1024.png" --out "$icons/PlayRO.iconset/icon_${size}x${size}.png" >/dev/null
		sips -z $((size * 2)) $((size * 2)) "$icons/icon-1024.png" --out "$icons/PlayRO.iconset/icon_${size}x${size}@2x.png" >/dev/null
	done
	iconutil -c icns "$icons/PlayRO.iconset" -o "$APP/Contents/Resources/PlayRO.icns"

	cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key><string>en</string>
	<key>CFBundleDisplayName</key><string>PlayRO</string>
	<key>CFBundleName</key><string>PlayRO</string>
	<key>CFBundleExecutable</key><string>PlayRO</string>
	<key>CFBundleIdentifier</key><string>$BUNDLE_ID_MAC</string>
	<key>CFBundleIconFile</key><string>PlayRO</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>0.1.0</string>
	<key>CFBundleVersion</key><string>1</string>
	<key>CFBundleSupportedPlatforms</key><array><string>MacOSX</string></array>
	<key>LSMinimumSystemVersion</key><string>$MAC_MIN</string>
	<key>LSApplicationCategoryType</key><string>public.app-category.role-playing-games</string>
	<key>NSHighResolutionCapable</key><true/>
	<key>NSSupportsAutomaticGraphicsSwitching</key><true/>
	<!-- game controllers drive the game and its menus (the GameController framework's own key, for parity with iOS) -->
	<key>GCSupportsControllerUserInteraction</key><true/>
	<key>NSHumanReadableCopyright</key><string>nostalRE (Apache 2.0), rAthena (GPLv3)</string>
</dict>
</plist>
EOF
	plutil -lint "$APP/Contents/Info.plist"

	if [ -n "${NOSTALRE_MAC_SIGN:-}" ]; then
		sign=("$NOSTALRE_MAC_SIGN")
	else
		sign=(-)
	fi
	for f in "$APP"/Contents/Frameworks/*.dylib; do
		codesign --force --sign "${sign[@]}" --timestamp=none "$f"
	done
	codesign --force --sign "${sign[@]}" --timestamp=none "$APP"
	codesign --verify --deep --strict --verbose=2 "$APP"
	du -sh "$APP"
	echo "exe sha256: $(shasum -a 256 "$APP/Contents/MacOS/PlayRO" | cut -d' ' -f1)"
	echo "Packaged: $APP"
}

do_install() {
	local dest="${NOSTALRE_MAC_INSTALL:-$HOME/Applications}"
	[ -d "$APP" ] || { echo "mac/build.sh package first" >&2; exit 1; }
	mkdir -p "$dest"
	rm -rf "$dest/PlayRO.app.new"
	ditto "$APP" "$dest/PlayRO.app.new"
	rm -rf "$dest/PlayRO.app"
	mv "$dest/PlayRO.app.new" "$dest/PlayRO.app"
	codesign --verify --deep --strict "$dest/PlayRO.app"
	echo "Installed: $dest/PlayRO.app (exe sha256 $(shasum -a 256 "$dest/PlayRO.app/Contents/MacOS/PlayRO" | cut -d' ' -f1))"
}

do_game() {
	local src="$GAME_SRC"   # common.sh: NOSTALRE_GAME_SRC, else $NOSTALRE_ASSETS/client, else data/client
	local game="${NOSTALRE_GAME:-$HOME/Library/Application Support/nostalRE/game}"
	[ -f "$src/data.grf" ] || { echo "no data.grf in $src" >&2; exit 1; }
	mkdir -p "$game"
	for item in data.grf DATA.INI BGM System data; do
		[ -e "$src/$item" ] && [ ! -e "$game/$item" ] && cp -c -R "$src/$item" "$game/"
	done
	if [ ! -e "$game/official_data.grf" ]; then
		if [ -f "$src/official_data.grf" ]; then cp -c "$src/official_data.grf" "$game/"
		elif [ -f "$(dirname "$src")/official_data.grf" ]; then cp -c "$(dirname "$src")/official_data.grf" "$game/"; fi
	fi
	ls -la "$game"
}

case "$step" in
	servers) do_servers ;;
	host) do_host ;;
	package) do_package ;;
	install) do_install ;;
	game) do_game ;;
	all) do_servers; do_host; do_package ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
