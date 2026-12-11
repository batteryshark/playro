#!/usr/bin/env bash
# Copies the kRO client files the game reads (4.5 GB: data.grf, official_data.grf, DATA.INI, BGM/, System/, data/)
# onto an Android device or emulator, into PlayRO's external app storage, where the app looks for them:
#   /sdcard/Android/data/com.batteryshark.playro/files/game/
# The APK does not carry them (APK size, and the files are the player's own). Install the APK and start it once first
# (Android makes the folder for the app), or this makes it.
# Usage: android/push-game.sh [-s SERIAL] [SRC]   SRC: the client folder (default: common.sh's GAME_SRC, the
#        project's data/client), official_data.grf taken from it or its parent. Without adb: copy the same files
#        over USB (MTP) into Android/data/com.batteryshark.playro/files/game/ on the phone.
set -euo pipefail
ANDROID_DIR="$(cd "$(dirname "$0")" && pwd)"
source "$ANDROID_DIR/../ios/scripts/common.sh"
ADB=(adb)
if [ "${1:-}" = "-s" ]; then ADB=(adb -s "$2"); shift 2; fi
SRC="${1:-$GAME_SRC}"
DEST=/sdcard/Android/data/com.batteryshark.playro/files/game
[ -f "$SRC/data.grf" ] || { echo "no data.grf in $SRC" >&2; exit 1; }
# the folder must be the app's own (made by the app at launch): one made by adb's shell user first stays the shell's
# (mode 2770) and the app cannot read through it
if ! "${ADB[@]}" shell test -d "$DEST"; then
	echo "starting PlayRO once so it makes its folder"
	"${ADB[@]}" shell am start -n com.batteryshark.playro/.PlayROActivity >/dev/null
	for _ in $(seq 60); do "${ADB[@]}" shell test -d "$DEST" && break; sleep 1; done
	"${ADB[@]}" shell am force-stop com.batteryshark.playro
fi
"${ADB[@]}" shell test -d "$DEST" || { echo "no $DEST: install PlayRO and start it once" >&2; exit 1; }
items=()
for item in data.grf DATA.INI BGM System data; do
	[ -e "$SRC/$item" ] && items+=("$SRC/$item")
done
if [ -f "$SRC/official_data.grf" ]; then items+=("$SRC/official_data.grf")
elif [ -f "$(dirname "$SRC")/official_data.grf" ]; then items+=("$(dirname "$SRC")/official_data.grf"); fi
for item in "${items[@]}"; do
	name="$(basename "$item")"
	# a file already there with the same size is skipped (a resumed copy)
	if [ -f "$item" ]; then
		have="$("${ADB[@]}" shell stat -c %s "$DEST/$name" 2>/dev/null | tr -d '\r' || true)"
		if [ "$have" = "$(stat -f %z "$item")" ]; then echo "= $name (already there)"; continue; fi
	fi
	echo "-> $name"
	"${ADB[@]}" push "$item" "$DEST/" >/dev/null
done
"${ADB[@]}" shell ls -la "$DEST"
