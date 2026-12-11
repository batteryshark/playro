#!/usr/bin/env bash
# Builds rAthena's login/char/map servers (server: SQLite, Renewal, PACKETVER 20250716) for macOS arm64 as
# in-process dylibs, the Mac twin of ios/scripts/build-servers.sh (frameworks) and deck/servers/build-servers.sh (.so):
#   libnostalre-login.dylib, libnostalre-char.dylib, libnostalre-map.dylib
#     each statically holds its own copy of rAthena common + 3rdparty, compiled -DRA_EMBEDDED -fvisibility=hidden,
#     exporting only nostalre_<server>_main / _shutdown / _running and, from the map server, ios/servers/map_save.cpp's
#     and map_compare.cpp's entry points. Mach-O's two-level namespace binds every internal reference inside its own
#     dylib, so the three servers' globals never meet in one process (as on iOS).
#   libnostalre-sqlite.dylib
#     the one SQLite all three (and the host's account.rs / save_data.rs) share: two SQLite copies in one process
#     break each other's POSIX locks (sqlite.org/howtocorrupt.html, 2.2.1)
# Homebrew is kept out of the configure (no /opt/homebrew dylib may end up linked); PCRE is off as on the Deck (only
# NPC `defpattern` uses it).
#
# Usage: mac/servers/build-servers.sh            Output: build/mac/servers/lib/*.dylib
set -euo pipefail
source "$(dirname "$0")/../../ios/scripts/common.sh"
MAC_MIN="${MAC_MIN:-13.0}"
out="$BUILD/mac/servers"
cm="$out/cmake"
obj="$out/obj"
lib="$out/lib"
mkdir -p "$cm" "$obj" "$lib"
sdk=macosx
sysroot="$(xcrun --sdk "$sdk" --show-sdk-path)"
triple="arm64-apple-macos$MAC_MIN"

flags="-DRA_EMBEDDED -fvisibility=hidden -fvisibility-inlines-hidden"
echo "== configure (macOS $MAC_MIN arm64, $sysroot)"
cmake -S "$RATHENA" -B "$cm" -G "Unix Makefiles" \
	-DCMAKE_OSX_SYSROOT="$sysroot" \
	-DCMAKE_OSX_ARCHITECTURES=arm64 \
	-DCMAKE_OSX_DEPLOYMENT_TARGET="$MAC_MIN" \
	-DCMAKE_BUILD_TYPE=Release \
	-DCMAKE_C_FLAGS="$flags" \
	-DCMAKE_CXX_FLAGS="$flags" \
	-DCMAKE_IGNORE_PREFIX_PATH="/opt/homebrew;/usr/local" \
	-DCMAKE_SYSTEM_IGNORE_PREFIX_PATH="/opt/homebrew;/usr/local" \
	-DENABLE_SQLITE=ON \
	-DENABLE_WEB_SERVER=OFF \
	-DWITH_PCRE=OFF \
	-DPACKETVER="$PACKETVER" \
	-DCMAKE_RUNTIME_OUTPUT_DIRECTORY="$cm/bin" \
	-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY="$cm/lib" \
	-DCMAKE_LIBRARY_OUTPUT_DIRECTORY="$cm/lib" >/dev/null

echo "== build (objects and static libraries; the executables link as a check that every symbol resolves)"
make -C "$cm" -j"$(sysctl -n hw.ncpu)" login-server char-server map-server 2>&1 | grep -E 'error|Linking|Built target' || true
[ -x "$cm/bin/map-server" ] || { echo "the map server did not build" >&2; exit 1; }

cc=(xcrun --sdk "$sdk" clang -target "$triple" -isysroot "$sysroot")
cxx=(xcrun --sdk "$sdk" clang++ -target "$triple" -isysroot "$sysroot")

echo "== libnostalre-sqlite.dylib"
# the same definitions as upstream's 3rdparty/sqlite/CMakeLists.txt; SQLite's API stays exported
"${cc[@]}" -dynamiclib -O2 -fPIC \
	-DSQLITE_DQS=3 -DSQLITE_THREADSAFE=1 -DSQLITE_DEFAULT_WAL_SYNCHRONOUS=1 \
	-DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_DEPRECATED \
	"$RATHENA/3rdparty/sqlite/sqlite3.c" \
	-install_name @rpath/libnostalre-sqlite.dylib \
	-o "$lib/libnostalre-sqlite.dylib"

inc=( -I"$RATHENA/src" -I"$cm/src" -I"$RATHENA/3rdparty/libconfig" -I"$RATHENA/3rdparty/yaml-cpp/include" \
	-I"$RATHENA/3rdparty/rapidyaml/src" -I"$RATHENA/3rdparty/rapidyaml/ext/c4core/src" )

for server in login char map; do
	echo "== libnostalre-$server.dylib"
	dir="$cm/src/$server/CMakeFiles/$server-server.dir"
	# the libraries the executable linked, as CMake wrote them (static archives; sqlite3 swapped for ours)
	libs=()
	for word in $(cat "$dir/link.txt"); do
		case "$word" in
			*libsqlite3*.a) ;;
			*.a)
				case "$word" in
					/*) libs+=("$word") ;;
					*) libs+=("$cm/src/$server/$word") ;;
				esac ;;
		esac
	done
	objs=()
	while IFS= read -r -d '' o; do objs+=("$o"); done < <(find "$dir" -name '*.o' -print0 | sort -z)

	"${cxx[@]}" -std=c++17 -O2 -fPIC -DRA_EMBEDDED -DRA_ENTRY_NAME="$server" -DPACKETVER="$PACKETVER" \
		-fvisibility=hidden -fvisibility-inlines-hidden "${inc[@]}" \
		-c "$IOS_DIR/servers/entry.cpp" -o "$obj/entry-$server.o"
	"${cc[@]}" -O2 -fPIC -fvisibility=hidden -c "$IOS_DIR/servers/entry_main.c" -o "$obj/entry_main-$server.o"
	extra=()
	exports=()
	if [ "$server" = map ]; then
		# map_save.cpp / map_compare.cpp touch the server's structures: compiled with the server's own flags
		flags_make="$dir/flags.make"
		for f in map_save map_compare map_walk; do
			# shellcheck disable=SC2046
			"${cxx[@]}" $(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make") -fPIC \
				-c "$IOS_DIR/servers/$f.cpp" -o "$obj/$f.o"
			extra+=("$obj/$f.o")
		done
		for s in save_all saved compare compared matchup matchedup stat_preview stat_previewed set_autoloot set_autoloot_filter walk walk_retargets; do
			exports+=(-Wl,-exported_symbol,"_nostalre_map_$s")
		done
	fi

	"${cxx[@]}" -dynamiclib \
		"$obj/entry-$server.o" "$obj/entry_main-$server.o" ${extra[@]+"${extra[@]}"} "${objs[@]}" "${libs[@]}" \
		-L"$lib" -lnostalre-sqlite -lz \
		-Wl,-exported_symbol,"_nostalre_${server}_main" \
		-Wl,-exported_symbol,"_nostalre_${server}_shutdown" \
		-Wl,-exported_symbol,"_nostalre_${server}_running" \
		${exports[@]+"${exports[@]}"} \
		-Wl,-dead_strip \
		-install_name "@rpath/libnostalre-$server.dylib" \
		-o "$lib/libnostalre-$server.dylib"
	# d35: never a private SQLite in a server (two copies in one process corrupt the save): all from libnostalre-sqlite
	defined=$(nm -m "$lib/libnostalre-$server.dylib" | grep -v undefined | grep -c ' _sqlite3_' || true)
	imported=$(nm -m "$lib/libnostalre-$server.dylib" | grep undefined | grep -c '_sqlite3_.*from libnostalre-sqlite' || true)
	if [ "$defined" != 0 ] || [ "$imported" = 0 ]; then
		echo "FATAL: libnostalre-$server.dylib has its own SQLite ($defined defined, $imported imported)" >&2
		exit 1
	fi
	echo "sqlite: $imported symbols from libnostalre-sqlite.dylib, none of its own"
	echo "exported: $(nm -gU "$lib/libnostalre-$server.dylib" | awk '{print $3}' | tr '\n' ' ')"
	echo "linked: $(otool -L "$lib/libnostalre-$server.dylib" | tail -n +2 | awk '{print $1}' | tr '\n' ' ')"
done
if otool -L "$lib"/*.dylib | grep -q -E '/opt/homebrew|/usr/local'; then
	echo "a dylib links a Homebrew library" >&2; exit 1
fi
ls -la "$lib"
echo "Built: $lib"
