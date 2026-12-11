# Shared paths and settings for the build scripts (sourced by ios/, mac/, windows/, linux/, android/ scripts).
IOS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROJECT="$(cd "$IOS_DIR/.." && pwd)"
RATHENA="$PROJECT/server"
CLIENT="$PROJECT/client"
BUILD="$PROJECT/build"

# the servers speak the client's one packet version (kRO 2025-07-16)
PACKETVER=20250716
IOS_MIN=16.0
# iOS bundle id: set PLAYRO_BUNDLE_ID to an id your Apple team can sign (e.g. com.yourname.playro)
BUNDLE_ID="${PLAYRO_BUNDLE_ID:-com.example.playro}"
APP_NAME=nostalRE

# the game files you supply (data/README.md): data/client holds the kRO client folder (data.grf, official_data.grf,
# DATA.INI, BGM/, System/, data/). NOSTALRE_ASSETS points at another folder laid out like data/;
# NOSTALRE_GAME_SRC / NOSTALRE_OFFICIAL_GRF override one item.
ASSETS="${NOSTALRE_ASSETS:-$PROJECT/data}"
GAME_SRC="${NOSTALRE_GAME_SRC:-$ASSETS/client}"
OFFICIAL_GRF="${NOSTALRE_OFFICIAL_GRF:-$GAME_SRC/official_data.grf}"
# optional era maps (data/README.md "Era maps"): merged over ios/assets/extra-data when present
ERA_MAPS="${NOSTALRE_ERA_MAPS:-$ASSETS/era-maps}"

# project-local toolchains: rustup and cargo state stay in the project (git-ignored)
export CARGO_HOME="${CARGO_HOME:-$PROJECT/.cargo}"
export RUSTUP_HOME="${RUSTUP_HOME:-$PROJECT/.rustup}"
export PATH="$CARGO_HOME/bin:$PATH"
[ "$(uname)" = Darwin ] && export DEVELOPER_DIR="${DEVELOPER_DIR:-/Applications/Xcode.app/Contents/Developer}"

# copies the client's extra data (ios/assets/extra-data: PlayRO's table rows) and, when present, your era maps
# (data/era-maps/data) into DEST/extra-data
copy_extra_data() {
	local dest="$1/extra-data"
	rm -rf "$dest"
	cp -R "$IOS_DIR/assets/extra-data" "$dest"
	if [ -d "$ERA_MAPS/data" ]; then
		cp -R "$ERA_MAPS/data/." "$dest/data/"
	else
		echo "note: no $ERA_MAPS/data: the era towns (Server Settings > Era) have no maps in this build (data/README.md)" >&2
	fi
	echo "extra data: $(find "$dest" -type f | wc -l | tr -d ' ') files"
}

# keeps identity hashes, team ids and device ids out of logs
_redact_words=()
if [ -n "${PLAYRO_TEAM_ID:-}" ]; then _redact_words+=("$PLAYRO_TEAM_ID"); fi
redact() {
	local args=(-E
		-e 's/[0-9A-Fa-f]{40}/<HASH>/g'
		-e 's/[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}/<UUID>/g'
		-e 's/[0-9A-Fa-f]{8}-[0-9A-Fa-f]{16}/<UDID>/g'
		-e 's/[[:<:]][0-9]{13,20}[[:>:]]/<NUMBER>/g'
		-e 's/\(([A-Z0-9]{10})\)/(<ID>)/g')
	local w
	for w in ${_redact_words[@]+"${_redact_words[@]}"}; do args+=(-e "s/$w/<TEAM>/g"); done
	sed "${args[@]}"
}
