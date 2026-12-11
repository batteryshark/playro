#!/usr/bin/env bash
# Builds rAthena's login/char/map servers (server, SQLite, Renewal, PACKETVER 20250716) for iOS as
# in-process frameworks, one per server:
#   NostalreLogin.framework, NostalreChar.framework, NostalreMap.framework
#     each statically holds its own copy of rAthena common + 3rdparty (yaml-cpp, ryml, libconfig...) with every
#     symbol hidden except nostalre_<server>_main / _shutdown / _running (ios/servers/entry.cpp), and the map
#     server's nostalre_map_save_all / _saved (ios/servers/map_save.cpp) and nostalre_map_compare / _compared
#     (ios/servers/map_compare.cpp, d26)
#   RASQLite.framework
#     the one SQLite all three share: they open the same ragnarok.db (WAL), and two SQLite copies in one process
#     break each other's POSIX locks (sqlite.org/howtocorrupt.html, 2.2.1)
# Compiled with -DRA_EMBEDDED: no process-wide signal handlers, per-server log file (server patches).
#
# Usage: ios/scripts/build-servers.sh sim|device
# Output: build/servers-<target>/frameworks/*.framework
set -euo pipefail
source "$(dirname "$0")/common.sh"

target="${1:?usage: build-servers.sh sim|device}"
case "$target" in
	sim) sdk=iphonesimulator; triple="arm64-apple-ios${IOS_MIN}-simulator"; platform=iPhoneSimulator ;;
	device) sdk=iphoneos; triple="arm64-apple-ios${IOS_MIN}"; platform=iPhoneOS ;;
	*) echo "unknown target: $target" >&2; exit 1 ;;
esac
sysroot="$(xcrun --sdk "$sdk" --show-sdk-path)"
out="$BUILD/servers-$target"
cm="$out/cmake"
fw="$out/frameworks"
obj="$out/obj"
mkdir -p "$cm" "$fw" "$obj"

flags="-DRA_EMBEDDED -fvisibility=hidden -fvisibility-inlines-hidden"
echo "== configure ($target, $sysroot)"
cmake -S "$RATHENA" -B "$cm" -G "Unix Makefiles" \
	-DCMAKE_SYSTEM_NAME=iOS \
	-DCMAKE_OSX_SYSROOT="$sdk" \
	-DCMAKE_OSX_ARCHITECTURES=arm64 \
	-DCMAKE_OSX_DEPLOYMENT_TARGET="$IOS_MIN" \
	-DCMAKE_BUILD_TYPE=Release \
	-DCMAKE_C_FLAGS="$flags" \
	-DCMAKE_CXX_FLAGS="$flags" \
	-DENABLE_SQLITE=ON \
	-DENABLE_WEB_SERVER=OFF \
	-DPACKETVER="$PACKETVER" \
	-DHAVE_TLS_EXITCODE=0 \
	-DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=BOTH \
	-DCMAKE_RUNTIME_OUTPUT_DIRECTORY="$cm/bin" \
	-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY="$cm/lib" \
	-DCMAKE_LIBRARY_OUTPUT_DIRECTORY="$cm/lib"

echo "== build (objects and static libraries; the executables link as a check that every symbol resolves)"
make -C "$cm" -j"$(sysctl -n hw.ncpu)" login-server char-server map-server

cc=(xcrun --sdk "$sdk" clang -target "$triple" -isysroot "$sysroot")
cxx=(xcrun --sdk "$sdk" clang++ -target "$triple" -isysroot "$sysroot")

# A framework's Info.plist (iOS wants one in every embedded framework)
framework_plist() { # name bundle-id
	cat > "$fw/$1.framework/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key><string>en</string>
	<key>CFBundleExecutable</key><string>$1</string>
	<key>CFBundleIdentifier</key><string>$2</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundleName</key><string>$1</string>
	<key>CFBundlePackageType</key><string>FMWK</string>
	<key>CFBundleShortVersionString</key><string>0.1.0</string>
	<key>CFBundleVersion</key><string>1</string>
	<key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
	<key>MinimumOSVersion</key><string>$IOS_MIN</string>
</dict>
</plist>
EOF
}

echo "== RASQLite.framework"
rm -rf "$fw/RASQLite.framework"
mkdir -p "$fw/RASQLite.framework"
# the same definitions as upstream's 3rdparty/sqlite/CMakeLists.txt; SQLite's API stays exported
"${cc[@]}" -dynamiclib -O2 -fPIC \
	-DSQLITE_DQS=3 -DSQLITE_THREADSAFE=1 -DSQLITE_DEFAULT_WAL_SYNCHRONOUS=1 \
	-DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_DEPRECATED \
	"$RATHENA/3rdparty/sqlite/sqlite3.c" \
	-install_name @rpath/RASQLite.framework/RASQLite \
	-o "$fw/RASQLite.framework/RASQLite"
framework_plist RASQLite "$BUNDLE_ID.rasqlite"

# include directories and definitions the servers were compiled with (for entry.cpp)
inc=( -I"$RATHENA/src" -I"$cm/src" -I"$RATHENA/3rdparty/libconfig" -I"$RATHENA/3rdparty/yaml-cpp/include" \
	-I"$RATHENA/3rdparty/rapidyaml/src" -I"$RATHENA/3rdparty/rapidyaml/ext/c4core/src" )

for server in login char map; do
	case "$server" in
		login) name=NostalreLogin ;;
		char) name=NostalreChar ;;
		map) name=NostalreMap ;;
	esac
	echo "== $name.framework"
	dir="$cm/src/$server/CMakeFiles/$server-server.dir"
	# the libraries the executable linked, as CMake wrote them (static archives; sqlite3 swapped for the framework)
	linktxt="$dir/link.txt"
	libs=()
	for word in $(cat "$linktxt"); do
		case "$word" in
			*.a)
				case "$word" in
					# d35: the archive is libsqlite3r.a: `*libsqlite3.a` never matched, so each server linked its own
					# private SQLite (four copies in one process: the d33 save corruption)
					*libsqlite3*.a) ;;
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
		# the save on request (map_save.cpp) touches the server's structures: compiled with the server's own flags
		flags_make="$dir/flags.make"
		# shellcheck disable=SC2046
		"${cxx[@]}" $(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make") -fPIC \
			-c "$IOS_DIR/servers/map_save.cpp" -o "$obj/map_save.o"
		# d26: the gear comparison's hypothetical equip (map_compare.cpp), the same way
		# shellcheck disable=SC2046
		"${cxx[@]}" $(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make") -fPIC \
			-c "$IOS_DIR/servers/map_compare.cpp" -o "$obj/map_compare.o"
		# d36: the move lab's direction-stream walk (map_walk.cpp), the same way
		# shellcheck disable=SC2046
		"${cxx[@]}" $(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make") -fPIC \
			-c "$IOS_DIR/servers/map_walk.cpp" -o "$obj/map_walk.o"
		extra+=("$obj/map_save.o" "$obj/map_compare.o" "$obj/map_walk.o")
		exports+=(-Wl,-exported_symbol,_nostalre_map_walk -Wl,-exported_symbol,_nostalre_map_walk_retargets)
		exports+=(-Wl,-exported_symbol,_nostalre_map_save_all -Wl,-exported_symbol,_nostalre_map_saved)
		exports+=(-Wl,-exported_symbol,_nostalre_map_compare -Wl,-exported_symbol,_nostalre_map_compared)
		# d27: the target's matchup, the stat preview
		exports+=(-Wl,-exported_symbol,_nostalre_map_matchup -Wl,-exported_symbol,_nostalre_map_matchedup)
		exports+=(-Wl,-exported_symbol,_nostalre_map_stat_preview -Wl,-exported_symbol,_nostalre_map_stat_previewed)
		# d28: the Auto-loot setting
		exports+=(-Wl,-exported_symbol,_nostalre_map_set_autoloot)
		# mG: its filter (item types, a list)
		exports+=(-Wl,-exported_symbol,_nostalre_map_set_autoloot_filter)
	fi

	rm -rf "$fw/$name.framework"
	mkdir -p "$fw/$name.framework"
	"${cxx[@]}" -dynamiclib \
		"$obj/entry-$server.o" "$obj/entry_main-$server.o" ${extra[@]+"${extra[@]}"} "${objs[@]}" "${libs[@]}" \
		-F"$fw" -framework RASQLite -lz \
		-Wl,-exported_symbol,"_nostalre_${server}_main" \
		-Wl,-exported_symbol,"_nostalre_${server}_shutdown" \
		-Wl,-exported_symbol,"_nostalre_${server}_running" \
		${exports[@]+"${exports[@]}"} \
		-Wl,-dead_strip \
		-install_name "@rpath/$name.framework/$name" \
		-o "$fw/$name.framework/$name"
	framework_plist "$name" "$BUNDLE_ID.$server"
	# d35: never again a private SQLite in a server: every sqlite3_ call must come from RASQLite.framework
	private=$(nm -m "$fw/$name.framework/$name" | grep -c ' _sqlite3_' || true)
	defined=$(nm -m "$fw/$name.framework/$name" | grep -v 'undefined' | grep -c ' _sqlite3_' || true)
	imported=$(nm -m "$fw/$name.framework/$name" | grep 'undefined' | grep -c 'from RASQLite' || true)
	if [ "$defined" != 0 ] || [ "$imported" = 0 ]; then
		echo "FATAL: $name.framework has its own SQLite ($defined sqlite3_ symbols defined, $imported from RASQLite)" >&2
		exit 1
	fi
	echo "sqlite: $imported symbols from RASQLite, none of its own ($private references)"
	echo "exported:"; nm -gU "$fw/$name.framework/$name"
	echo "linked:"; otool -L "$fw/$name.framework/$name"
done
ls -la "$fw"/*/
echo "Built: $fw"
