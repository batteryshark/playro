#!/usr/bin/env bash
# Builds and installs the native Deck host on the Deck itself (SteamOS), inside a Steam Runtime "sniper" SDK
# distrobox (BUILDING.md "Steam Deck (native)"). The AppImage (linux/build.sh) is the simpler route to the Deck;
# this one builds deck/host, the Deck-only executable.
# Usage: deck/build-deck.sh [servers|host|install|all]   (run from a clone of this repository on the Deck)
#   servers  deck/servers/build-servers.sh: libnostalre-{login,char,map,sqlite}.so into app/lib
#   host     cargo build of deck/host (nostalre-deck) against those libraries
#   install  app/bin/nostalre-deck, app/bin/hud (the HUD's art), app/server (conf/db/npc, the empty
#            ragnarok.db, ios/server-data, the Deck's autosave), app/extra-data
# Layout: ~/nostalre/{build (objects), app (the install), game (your game files), rust (rustup and cargo)}
# Env: NOSTALRE_BUILD, NOSTALRE_APP (another install folder), NOSTALRE_BOX (the distrobox, default nostalre-sniper)
set -euo pipefail
BASE="$HOME/nostalre"
DECK="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")" && pwd)"
SRC="$(cd "$DECK/.." && pwd)"
BUILD="${NOSTALRE_BUILD:-$BASE/build}"
APP="${NOSTALRE_APP:-$BASE/app}"
BOX="${NOSTALRE_BOX:-nostalre-sniper}"
step="${1:-all}"

in_box() {
	distrobox enter "$BOX" -- bash -lc "
set -euo pipefail
export RUSTUP_HOME='$BASE/rust/rustup' CARGO_HOME='$BASE/rust/cargo'
export PATH=\"\$CARGO_HOME/bin:\$PATH\"
$1"
}

do_servers() {
	in_box "'$DECK/servers/build-servers.sh' '$SRC' '$BUILD/servers' '$APP/lib'"
}

do_host() {
	in_box "cd '$DECK/host' && NOSTALRE_SERVER_LIBS='$APP/lib' CARGO_TARGET_DIR='$BUILD/cargo' cargo build --release"
}

do_install() {
	mkdir -p "$APP/bin" "$APP/server"
	install -m 755 "$BUILD/cargo/release/nostalre-deck" "$APP/bin/nostalre-deck"
	rm -rf "$APP/bin/hud" && mkdir -p "$APP/bin/hud" && cp "$SRC"/ios/assets/hud/*.png "$APP/bin/hud/"
	# the client's extra data (ios/assets/extra-data, plus data/era-maps when present), linked by the host after
	# the game folder's loose files
	rm -rf "$APP/extra-data" && cp -r "$SRC/ios/assets/extra-data" "$APP/extra-data"
	[ -d "$SRC/data/era-maps/data" ] && cp -r "$SRC/data/era-maps/data/." "$APP/extra-data/data/"
	# server data: as ios/scripts/package.sh (conf/db/npc with import/ from import-tmpl, ios/server-data)
	stage="$BUILD/server-data"
	rm -rf "$stage" && mkdir -p "$stage"
	cp -r "$SRC/server/conf" "$SRC/server/db" "$SRC/server/npc" "$stage/"
	for tmpl in "$stage/conf/import-tmpl" "$stage/conf/msg_conf/import-tmpl" "$stage/db/import-tmpl"; do
		[ -d "${tmpl%-tmpl}" ] || cp -r "$tmpl" "${tmpl%-tmpl}"
	done
	cp -r "$SRC/ios/server-data/npc/." "$stage/npc/"
	cat "$SRC/ios/server-data/map_conf.append.txt" >> "$stage/conf/import/map_conf.txt"
	cat "$SRC/ios/server-data/scripts_custom.append.txt" >> "$stage/npc/scripts_custom.conf"
	# d28: drops on the ground (the Auto-loot setting brings them to the bag)
	cat "$SRC/ios/server-data/battle_conf.append.txt" >> "$stage/conf/import/battle_conf.txt"
	# d29: no flood guard on the app's own localhost links (a resume's reconnects tripped it)
	cat "$SRC/ios/server-data/packet_conf.append.txt" >> "$stage/conf/import/packet_conf.txt"
	# d48: Classic Payon's map ids and cells, as package.sh
	cat "$SRC/ios/server-data/db/import/map_index.append.txt" >> "$stage/db/import/map_index.txt"
	cp "$SRC/ios/server-data/db/import/map_cache.dat" "$stage/db/import/map_cache.dat"
	# d50: quest ids our scripts add (the Satan Morroc story), read after db/re/quest_db.yml
	if [ -f "$SRC/ios/server-data/db/import/quest_db.yml" ]; then cp "$SRC/ios/server-data/db/import/quest_db.yml" "$stage/db/import/quest_db.yml"; fi
	# mF: PlayRO's achievements (900000+, ios/scripts/playro-achievements.py), read after db/re/achievement_db.yml
	if [ -f "$SRC/ios/server-data/db/import/achievement_db.yml" ]; then cp "$SRC/ios/server-data/db/import/achievement_db.yml" "$stage/db/import/achievement_db.yml"; fi
	# ws: the Wing Smith's wings with bonuses (Id + the fields changed), read after db/re/item_db_*.yml
	if [ -f "$SRC/ios/server-data/db/import/item_db.yml" ]; then cp "$SRC/ios/server-data/db/import/item_db.yml" "$stage/db/import/item_db.yml"; fi
	# the Deck: the map server's own autosave every 60 s (rAthena's default 300 s; FINDINGS risk 3)
	printf '// nostalRE Deck (deck/build-deck.sh): save online characters every 60 s\nautosave_time: 60\n' \
		>> "$stage/conf/import/map_conf.txt"
	rm -rf "$APP/server.new" && mkdir -p "$APP/server.new"
	cp -r "$stage/conf" "$stage/db" "$stage/npc" "$APP/server.new/"
	sql="$SRC/server/sql-files"
	python3 -I "$SRC/server/tools/mysql2sqlite.py" \
		"$sql/main.sql" "$sql/logs.sql" "$sql/web.sql" "$sql/roulette_default_data.sql" \
		| sqlite3 -bail "$APP/server.new/ragnarok.db" >/dev/null
	echo "tables: $(sqlite3 "$APP/server.new/ragnarok.db" "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'")"
	rm -rf "$APP/server" && mv "$APP/server.new" "$APP/server"
	git -C "$SRC" rev-parse --short HEAD > "$APP/SOURCE" 2>/dev/null || true
	ls -la "$APP" "$APP/bin" "$APP/lib"
}

case "$step" in
	servers) do_servers ;;
	host) do_host ;;
	install) do_install ;;
	all) do_servers; do_host; do_install ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
