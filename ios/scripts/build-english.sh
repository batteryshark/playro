#!/usr/bin/env bash
# The English translation's loose files for the game folder's data/, as the nostalRE launcher's
# scripts/import-english.py makes them, all under build/english/ (never committed: the translation has no license):
#   build/english/importer/scripts/import-english.py from github.com/si-klyde/nostalre-launcher (GPL-3.0) at a pinned commit, sha256 checked
#   build/english/ROenglishRE/      sparse clone of https://github.com/llchrisll/ROenglishRE (the script's docstring)
#   build/english/bin/luac5.1       Lua 5.1.5 from lua.org (checksum pinned), for iteminfo_en.lub
#   build/english/game-data/data/   the import (packaged by each platform's build; run-device.sh english copies it to an iPhone)
# Usage: ios/scripts/build-english.sh
set -euo pipefail
source "$(dirname "$0")/common.sh"

out="$BUILD/english"
mkdir -p "$out"
if [ ! -d "$out/ROenglishRE/.git" ]; then
	git clone --depth 1 --filter=blob:none --sparse https://github.com/llchrisll/ROenglishRE.git "$out/ROenglishRE"
	git -C "$out/ROenglishRE" sparse-checkout set Translation/Renewal/data Translation/Renewal/SystemEN \
		Translation/Pre-Renewal/SystemEN "Translation/Pre-Renewal/data/lua files/skillinfoz"
fi
echo "ROenglishRE $(git -C "$out/ROenglishRE" log -1 --format='%H %ci')"

# the launcher's importer (removed from the launcher after this commit, when its app took the job over)
# (it reads rAthena's skill db from ../server/db/re beside its scripts/ folder: a link to this repo's server/)
importer="$out/importer/scripts/import-english.py"
mkdir -p "$out/importer/scripts"
[ -e "$out/importer/server" ] || ln -sfn "$RATHENA" "$out/importer/server"
importer_rev=9a7cfa579c3e6eb9a55102048ffc434b3b931127
importer_sha256=ed306bc1f299bae987d54ac344f8ed66d998e8d0d51aa8ff2711297e81e087cb
if ! echo "$importer_sha256  $importer" | shasum -a 256 -c >/dev/null 2>&1; then
	curl -fsSLo "$importer" "https://raw.githubusercontent.com/si-klyde/nostalre-launcher/$importer_rev/scripts/import-english.py"
	echo "$importer_sha256  $importer" | shasum -a 256 -c
fi

if [ ! -x "$out/bin/luac5.1" ]; then
	src="$out/lua51-src"
	mkdir -p "$src" "$out/bin"
	curl -fsSLo "$src/lua-5.1.5.tar.gz" https://www.lua.org/ftp/lua-5.1.5.tar.gz
	echo "2640fc56a795f29d28ef15e13c34a47e223960b0240e8cb0a82d9b0738695333  $src/lua-5.1.5.tar.gz" | shasum -a 256 -c
	tar xzf "$src/lua-5.1.5.tar.gz" -C "$src"
	(cd "$src/lua-5.1.5/src" && cc -O2 -o "$out/bin/luac5.1" luac.c print.c \
		$(ls l*.c | grep -v -E '^(lua|luac)\.c$') -lm)
fi
"$out/bin/luac5.1" -v

rm -rf "$out/game-data"
PATH="$out/bin:$PATH" python3 "$IOS_DIR/scripts/english-import.py" "$out/ROenglishRE" "$out/game-data"
echo "files: $(find "$out/game-data/data" -type f | wc -l | tr -d ' '), $(du -sh "$out/game-data/data" | cut -f1)"
