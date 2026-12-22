#!/usr/bin/env bash
# Builds rAthena's login/char/map servers (server: SQLite, Renewal, PACKETVER 20250716) for Android (arm64,
# API 31+) as in-process ELF shared objects, the Android twin of deck/servers/build-servers.sh (and of
# ios/scripts/build-servers.sh's frameworks):
#   libnostalre-login.so, libnostalre-char.so, libnostalre-map.so
#     each statically holds its own copy of rAthena common + 3rdparty, compiled -DRA_EMBEDDED and
#     -fvisibility=hidden; a version script exports only nostalre_<server>_main / _shutdown / _running and, from the
#     map server, ios/servers/map_save.cpp's, map_compare.cpp's and map_walk.cpp's entry points. -Bsymbolic keeps
#     every internal reference inside its own library, so the three servers' globals never meet in one process.
#   libnostalre-sqlite.so
#     the one SQLite all three (and the host's account.rs) share: two SQLite copies in one process break each other's
#     POSIX locks (sqlite.org/howtocorrupt.html, 2.2.1)
#   libc++_shared.so
#     the NDK's C++ runtime the servers link (ANDROID_STL=c++_shared): one copy in the APK
# PCRE is off (-DWITH_PCRE=OFF): Android has no libpcre; only NPC `defpattern` uses it (as the Deck).
#
# Usage: android/servers/build-servers.sh          (env: ANDROID_NDK_HOME, default the newest under
#        ~/Library/Android/sdk/ndk; ANDROID_API, default 31)
# Output: build/android/servers/lib/*.so  (objects: build/android/servers/cmake, obj)
set -euo pipefail
to_win_if_needed() {
        local p="$1"
        if command -v cygpath >/dev/null 2>&1; then
                cygpath -m "$p"
        else
                printf '%s\n' "$p"
        fi
}
ANDROID_DIR="$(cd "$(dirname "$0")/.." && pwd)"
source "$ANDROID_DIR/../ios/scripts/common.sh"
source "$ANDROID_DIR/env.sh"

OUT="${NOSTALRE_ANDROID_SERVERS:-$BUILD/android/servers}"
cm="$OUT/cmake"
obj="$OUT/obj"
lib="$OUT/lib"
mkdir -p "$cm" "$obj" "$lib"
IOS_SERVERS="$IOS_DIR/servers"

flags="-DRA_EMBEDDED -fPIC -fvisibility=hidden -fvisibility-inlines-hidden"
echo "== configure (NDK $(basename "$ANDROID_NDK_HOME"), android-$ANDROID_API arm64-v8a)"
cmake -S "$RATHENA" -B "$cm" -G "Unix Makefiles" \
	-DCMAKE_TOOLCHAIN_FILE="$ANDROID_NDK_HOME/build/cmake/android.toolchain.cmake" \
	-DANDROID_ABI=arm64-v8a \
	-DANDROID_PLATFORM="android-$ANDROID_API" \
	-DANDROID_STL=c++_shared \
	-DCMAKE_BUILD_TYPE=Release \
	-DCMAKE_POSITION_INDEPENDENT_CODE=OFF \
	-DCMAKE_C_FLAGS="$flags" \
	-DCMAKE_CXX_FLAGS="$flags" \
	-DENABLE_SQLITE=ON \
	-DENABLE_WEB_SERVER=OFF \
	-DWITH_PCRE=OFF \
	-DPACKETVER="$PACKETVER" \
	-DHAVE_TLS_EXITCODE=0 \
	-DHAVE_MONOTONIC_CLOCK_EXITCODE=0 \
	-DCMAKE_FIND_ROOT_PATH_MODE_INCLUDE=BOTH \
	-DRT_LIBRARY=c \
	-DCMAKE_RUNTIME_OUTPUT_DIRECTORY="$cm/bin" \
	-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY="$cm/lib" \
	-DCMAKE_LIBRARY_OUTPUT_DIRECTORY="$cm/lib" >"$OUT/configure.log" 2>&1 || { tail -40 "$OUT/configure.log" >&2; exit 1; }

echo "== build (objects and static libraries; the executables link as a check that every symbol resolves)"
NCPU="$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)"
make -C "$cm" -j"$NCPU" login-server char-server map-server >"$OUT/make.log" 2>&1 \
	|| { grep -E 'error' "$OUT/make.log" | head -40 >&2; tail -20 "$OUT/make.log" >&2; exit 1; }
[ -f "$cm/bin/map-server" ] || { echo "the map server did not build" >&2; exit 1; }

echo "== libnostalre-sqlite.so"
# the same definitions as upstream's 3rdparty/sqlite/CMakeLists.txt; SQLite's API stays exported
"$CC_ANDROID" -shared -O2 -fPIC \
	-DSQLITE_DQS=3 -DSQLITE_THREADSAFE=1 -DSQLITE_DEFAULT_WAL_SYNCHRONOUS=1 \
	-DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_DEPRECATED \
	"$RATHENA/3rdparty/sqlite/sqlite3.c" \
	-Wl,-soname,libnostalre-sqlite.so -lm -ldl \
	-o "$lib/libnostalre-sqlite.so"

inc=( -I"$RATHENA/src" -I"$cm/src" -I"$RATHENA/3rdparty/libconfig" -I"$RATHENA/3rdparty/yaml-cpp/include" \
	-I"$RATHENA/3rdparty/rapidyaml/src" -I"$RATHENA/3rdparty/rapidyaml/ext/c4core/src" )

for server in login char map; do
        echo "== libnostalre-$server.so"
        dir="$cm/src/$server/CMakeFiles/$server-server.dir"
        objs=()
        while IFS= read -r -d '' o; do
                case "$(basename "$o")" in
                        *main.cpp.o) ;;
                        *) objs+=("$o") ;;
                esac
        done < <(find "$dir" -name '*.o' -print0 | sort -z)

        static_libs=()
        for name in libcommon_baser.a libcommonr.a librymlr.a libyaml-cppr.a; do
                if [ -f "$cm/lib/$name" ]; then
                        static_libs+=("$cm/lib/$name")
                fi
        done

        "$CXX_ANDROID" -std=c++17 -O2 -fPIC -DRA_EMBEDDED -DRA_ENTRY_NAME="$server" -DPACKETVER="$PACKETVER" \
                -fvisibility=hidden -fvisibility-inlines-hidden "${inc[@]}" \
                -c "$IOS_SERVERS/entry.cpp" -o "$obj/entry-$server.o"
        "$CC_ANDROID" -O2 -fPIC -fvisibility=hidden -c "$IOS_SERVERS/entry_main.c" -o "$obj/entry_main-$server.o"
        extra=()
        exports="nostalre_${server}_main; nostalre_${server}_shutdown; nostalre_${server}_running;"
        if [ "$server" = map ]; then
                flags_make="$dir/flags.make"
                map_args=()
                while IFS= read -r line; do
                        eval "parsed=($line)"
                        map_args+=("${parsed[@]}")
                done < <(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make")
                for f in map_save map_compare map_walk; do
                        "$CXX_ANDROID" "${map_args[@]}" -fPIC \
                                -c "$IOS_SERVERS/$f.cpp" -o "$obj/$f.o"
                        extra+=("$obj/$f.o")
                done
                exports+=" nostalre_map_save_all; nostalre_map_saved; nostalre_map_compare; nostalre_map_compared;"
                exports+=" nostalre_map_matchup; nostalre_map_matchedup; nostalre_map_stat_preview; nostalre_map_stat_previewed;"
                exports+=" nostalre_map_set_autoloot; nostalre_map_set_autoloot_filter;"
                exports+=" nostalre_map_walk; nostalre_map_walk_retargets;"
        fi
        printf '{\n  global: %s\n  local: *;\n};\n' "$exports" > "$obj/$server.map"

        rsp="$obj/link-$server.rsp"
        : > "$rsp"
        for item in "$obj/entry-$server.o" "$obj/entry_main-$server.o" ${extra[@]+"${extra[@]}"} "${objs[@]}"; do
                printf '"%s"\n' "$(to_win_if_needed "$item")" >> "$rsp"
        done
        if [ "${#static_libs[@]}" -gt 0 ]; then
                printf '%s\n' "-Wl,--whole-archive" >> "$rsp"
                for item in "${static_libs[@]}"; do
                        printf '"%s"\n' "$(to_win_if_needed "$item")" >> "$rsp"
                done
                printf '%s\n' "-Wl,--no-whole-archive" >> "$rsp"
        fi
        rsp_win="$(to_win_if_needed "$rsp")"
        lib_win="$(to_win_if_needed "$lib")"
        map_win="$(to_win_if_needed "$obj/$server.map")"
        out_so_win="$(to_win_if_needed "$lib/libnostalre-$server.so")"
        "$CXX_ANDROID" -shared -fPIC \
                "@$rsp_win" \
                -L"$lib_win" -lnostalre-sqlite -lz -llog -ldl -lm \
                -Wl,--version-script="$map_win" -Wl,-Bsymbolic -Wl,--gc-sections -Wl,--no-undefined \
                -Wl,-z,max-page-size=16384 \
                -Wl,-soname,"libnostalre-$server.so" \
                -o "$out_so_win"
        defined=$("$NM_ANDROID" "$lib/libnostalre-$server.so" | grep -cE ' [tTdDbBrR] sqlite3_' || true)
        imported=$("$NM_ANDROID" -D --undefined-only "$lib/libnostalre-$server.so" | grep -c ' sqlite3_' || true)
        if [ "$defined" != 0 ] || [ "$imported" = 0 ]; then
                echo "FATAL: libnostalre-$server.so has its own SQLite ($defined defined, $imported imported)" >&2
                exit 1
        fi
        echo "sqlite: $imported symbols from libnostalre-sqlite.so, none of its own"
        echo "exported: $("$NM_ANDROID" -D --defined-only "$lib/libnostalre-$server.so" | awk '$2=="T"{print $3}' | tr '\n' ' ')"
done
cp "$ANDROID_SYSROOT/usr/lib/aarch64-linux-android/libc++_shared.so" "$lib/"
ls -la "$lib"
echo "Built: $lib"
