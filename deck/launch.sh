#!/usr/bin/env bash
# PlayRO on the Steam Deck (native host): runs ~/nostalre/app/bin/nostalre-deck, which plays like the iOS app:
# rAthena's three servers in-process, no login (the `player` account), the touch HUD, controllers through Steam
# Input, saves on quit and before sleep. Point a non-Steam shortcut here; deck/README.md has the rest.
#   launch.sh                  play
#   launch.sh export [file]    the save to ~/nostalRE-saves (or file)
#   launch.sh import <file>    a save in (the game must be closed; the current one is kept beside it)
# Environment: NOSTALRE_X11=1 runs under Xwayland in Desktop Mode (xdotool tests; Game Mode is X11 anyway),
# NOSTALRE_WINDOWED=1, NOSTALRE_GAME=<dir>, NOSTALRE_HANDHELD=0 (the desktop UI); more in
# ~/.local/share/nostalRE/env.txt. Logs: ~/.local/share/nostalRE/logs/.
set -euo pipefail
# NOSTALRE_APP_DIR runs another install (deck/build-deck.sh with NOSTALRE_APP)
EXE="${NOSTALRE_APP_DIR:-$HOME/nostalre/app}/bin/nostalre-deck"
[ -x "$EXE" ] || { echo "no $EXE: build it first (deck/README.md: build-deck.sh all)"; exit 1; }
if [ "${1:-}" != export ] && [ "${1:-}" != import ]; then
	if [ "${NOSTALRE_X11:-}" = 1 ]; then
		unset WAYLAND_DISPLAY
	fi
fi
exec "$EXE" "$@"
