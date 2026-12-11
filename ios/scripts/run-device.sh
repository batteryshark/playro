#!/usr/bin/env bash
# The signed app (sign-device.sh) on your iPhone, through devicectl over the existing pairing:
#   state                  lock state of the phone
#   install                install build/app-device/nostalRE.app
#   game                   copy the game folder into the app's Documents/nostalRE (skips files already there and
#                          unchanged); the app's last log must show the free space it needs
#   english                copy the English translation's loose files (build-english.sh, ~91 MB) into the game
#                          folder's data/ (the GRFs stay as they are)
#   launch <tag> [secs]    launch, wait, screenshot (devicectl capture), pull the app's logs into build/device-logs/
#   logs <tag>             pull Documents/nostalRE-logs into build/device-logs/device-<name>-<tag>.log
#   env <file|->           Documents/env.txt from a file (- removes it)
#   put <file> <dest>      one file into the app container (e.g. a script for NOSTALRE_SCRIPT)
#   stop                   terminate the app
# Output goes through redact (common.sh): no identity hashes, team or device ids.
# Usage: ios/scripts/run-device.sh <command> [args]
set -euo pipefail
source "$(dirname "$0")/common.sh"

cmd="${1:?usage: run-device.sh state|install|game|english|launch|logs|env|put|stop}"
shift
app="${NOSTALRE_DEVICE_APP:-$BUILD/app-device/$APP_NAME.app}"  # NOSTALRE_DEVICE_APP: another signed bundle
work="$BUILD/device"
EVIDENCE="$BUILD/device-logs"
DEVICE_NAME="${NOSTALRE_DEVICE_NAME:?set NOSTALRE_DEVICE_NAME to your iPhone's name or UDID (xcrun devicectl list devices)}"
mkdir -p "$work" "$EVIDENCE"
dc() { xcrun devicectl "$@" 2>&1 | redact; return "${PIPESTATUS[0]}"; }
container=(--domain-type appDataContainer --domain-identifier "$BUNDLE_ID")

pull_logs() { # tag
	rm -rf "$work/logs"
	mkdir -p "$work/logs"
	dc device copy from --device "$DEVICE_NAME" "${container[@]}" \
		--source Documents/nostalRE-logs --destination "$work/logs" >/dev/null || { echo "no logs pulled"; return 1; }
	local f base
	while IFS= read -r -d '' f; do
		base="$(basename "$f" .log)"
		case "$base" in *.prev) continue ;; esac
		redact < "$f" > "$EVIDENCE/device-$base-$1.log"
		echo "== $base: $(wc -l < "$f" | tr -d ' ') lines -> build/device-logs/device-$base-$1.log"
	done < <(find "$work/logs" -name '*.log' -print0)
}

case "$cmd" in
	state)
		dc device info lockState --device "$DEVICE_NAME" | grep -v -i identifier
		;;
	install)
		[ -f "$app/embedded.mobileprovision" ] || { echo "sign-device.sh first" >&2; exit 1; }
		dc device install app --device "$DEVICE_NAME" "$app"
		;;
	game)
		need=$(( $(stat -f %z "$GAME_SRC/data.grf") + $(stat -f %z "$OFFICIAL_GRF") + $(du -sk "$GAME_SRC/BGM" "$GAME_SRC/System" | awk '{s+=$1} END {print s*1024}') ))
		echo "game folder: $(( need / 1000000 )) MB"
		free="$(grep -ho 'free space: [0-9.]* GB' "$work/logs/client.log" 2>/dev/null | tail -1 | awk '{print $3}')"
		if [ -z "$free" ]; then
			echo "the app's free space is unknown: launch it once first (launch <tag>)" >&2; exit 1
		fi
		echo "free on the phone (app's last log): $free GB"
		python3 -c "import sys; sys.exit(0 if float('$free') * 1e9 > $need * 1.1 else 1)" \
			|| { echo "not enough free space on the phone" >&2; exit 1; }
		for f in data.grf DATA.INI; do
			echo "-- $f"
			dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "$GAME_SRC/$f" --destination "Documents/nostalRE/$f"
		done
		echo "-- official_data.grf"
		dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "$OFFICIAL_GRF" --destination Documents/nostalRE/official_data.grf
		for d in System BGM; do
			echo "-- $d/"
			dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "$GAME_SRC/$d" --destination "Documents/nostalRE/$d"
		done
		;;
	english)
		src="$BUILD/english/game-data/data"
		[ -d "$src" ] || { echo "no $src: build-english.sh first" >&2; exit 1; }
		echo "-- data/ ($(find "$src" -type f | wc -l | tr -d ' ') files, $(du -sh "$src" | cut -f1))"
		dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "$src" --destination Documents/nostalRE/data | tail -3
		;;
	launch)
		tag="${1:?launch <tag> [seconds]}"
		secs="${2:-60}"
		dc device process launch --device "$DEVICE_NAME" --terminate-existing "$BUNDLE_ID"
		n=0
		for (( t = 0; t < secs; t += 20 )); do
			sleep 20
			n=$((n + 1))
			dc device capture screenshot --device "$DEVICE_NAME" \
				--destination "$EVIDENCE/device-screenshot-$tag-$(printf %02d "$n").png" | tail -1 || true
		done
		pull_logs "$tag"
		grep -hE "free space|player account|listens|servers ready|connected to|Login accepted|Received [0-9]+ char|Entering map|panic|ERROR" \
			"$EVIDENCE/device-client-$tag.log" 2>/dev/null | cut -c1-200 || true
		;;
	logs)
		pull_logs "${1:?logs <tag>}"
		;;
	env)
		src="${1:?env <file|->}"
		if [ "$src" = - ]; then
			printf '' > "$work/env.txt"
		else
			cp "$src" "$work/env.txt"
		fi
		dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "$work/env.txt" --destination Documents/env.txt
		;;
	put)
		dc device copy to --device "$DEVICE_NAME" "${container[@]}" --source "${1:?put <file> <dest>}" --destination "${2:?put <file> <dest>}"
		;;
	stop)
		pid="$(xcrun devicectl device info processes --device "$DEVICE_NAME" 2>/dev/null | grep "$APP_NAME.app/nostalre-ios" | awk '{print $1}' | head -1)"
		[ -n "$pid" ] && dc device process terminate --device "$DEVICE_NAME" --pid "$pid" || echo "not running"
		;;
	*) echo "unknown command $cmd" >&2; exit 1 ;;
esac
