#!/usr/bin/env bash
# Builds rAthena's login/char/map servers (server: SQLite, Renewal, PACKETVER 20250716) for Windows x86_64 as
# in-process DLLs, cross-compiled on the Mac with Homebrew's mingw-w64 (GCC, the UCRT runtime every Windows 10/11 has).
# The Windows twin of mac/servers/build-servers.sh (dylibs) and deck/servers/build-servers.sh (.so):
#   libnostalre-login.dll, libnostalre-char.dll, libnostalre-map.dll
#     each statically holds its own copy of rAthena common + 3rdparty (and of libstdc++/libgcc/winpthread: no MinGW
#     runtime DLL ships), compiled -DRA_EMBEDDED; a .def file exports only nostalre_<server>_main / _shutdown /
#     _running and, from the map server, ios/servers/map_save.cpp's, map_compare.cpp's and map_walk.cpp's entry
#     points. A PE DLL binds every internal reference inside itself, so the three servers' globals never meet in one
#     process (as Mach-O's two-level namespace on the Mac, -Bsymbolic on the Deck).
#   libnostalre-sqlite.dll
#     the one SQLite all three (and the host's account.rs / save_data.rs) share: two SQLite copies in one process
#     break each other's locks (sqlite.org/howtocorrupt.html); also nostalre_setenv (win_env.c: the UCRT's getenv)
#   lib*.dll.a: their import libraries, for the host's link (windows/host/build.rs)
# zlib: rAthena's 3rdparty/zlib has only an MSVC zlib.dll (it needs VCRUNTIME140.dll, which a friend's PC may lack),
# so zlib is built here from Homebrew's zlib source tarball (`brew fetch --build-from-source zlib`) as a static
# library. PCRE is off as on the Mac and the Deck (only NPC `defpattern` uses it).
#
# Needs: brew install mingw-w64 cmake. Usage: windows/servers/build-servers.sh   Output: build/windows/servers/lib/
# PLAYRO_WIN_RATHENA: another rAthena tree (default server).
set -euo pipefail
WIN_DIR="$(cd "$(dirname "$0")/.." && pwd)"
source "$WIN_DIR/../ios/scripts/common.sh"
RATHENA="${PLAYRO_WIN_RATHENA:-$RATHENA}"
T=x86_64-w64-mingw32
command -v $T-g++ >/dev/null || { echo "no $T-g++: brew install mingw-w64" >&2; exit 1; }
out="$BUILD/windows/servers"
cm="$out/cmake"
obj="$out/obj"
lib="$out/lib"
zl="$out/zlib"
mkdir -p "$cm" "$obj" "$lib"
jobs="$(sysctl -n hw.ncpu 2>/dev/null || nproc)"

# --- zlib (static, from Homebrew's source tarball; built once)
if [ ! -f "$zl/libz.a" ]; then
	echo "== zlib"
	tarball="$(brew --cache --build-from-source zlib)"
	[ -f "$tarball" ] || brew fetch --build-from-source zlib >/dev/null
	rm -rf "$zl" && mkdir -p "$zl/src" "$zl/include"
	tar -xzf "$tarball" -C "$zl/src" --strip-components=1
	for f in adler32 compress crc32 deflate gzclose gzlib gzread gzwrite infback inffast inflate inftrees trees uncompr zutil; do
		$T-gcc -O2 -c "$zl/src/$f.c" -o "$zl/$f.o"
	done
	$T-ar rcs "$zl/libz.a" "$zl"/*.o
	cp "$zl/src/zlib.h" "$zl/src/zconf.h" "$zl/include/"
	echo "zlib $(sed -n 's/^#define ZLIB_VERSION "\(.*\)"/\1/p' "$zl/include/zlib.h")"
fi

# localtime_r (sql_sqlite.cpp) is MinGW's under _POSIX_THREAD_SAFE_FUNCTIONS
flags="-DRA_EMBEDDED -D_POSIX_THREAD_SAFE_FUNCTIONS=200112L"
echo "== configure (Windows x86_64, mingw-w64 $($T-gcc -dumpversion))"
# try_run / check_function_exists cannot run or link Windows code here: their answers are given (TLS works; MinGW has
# getaddrinfo in ws2_32); librt does not exist on Windows (RT_LIBRARY = ws2_32, which every server needs anyway)
cmake -S "$RATHENA" -B "$cm" -G "Unix Makefiles" \
	-DCMAKE_TOOLCHAIN_FILE="$WIN_DIR/servers/mingw-w64.cmake" \
	-DCMAKE_BUILD_TYPE=Release \
	-DCMAKE_C_FLAGS="$flags" \
	-DCMAKE_CXX_FLAGS="$flags" \
	-DCMAKE_CXX_STANDARD_LIBRARIES="-lws2_32 -lwinmm -lmswsock" \
	-DENABLE_SQLITE=ON \
	-DENABLE_WEB_SERVER=OFF \
	-DWITH_PCRE=OFF \
	-DPACKETVER="$PACKETVER" \
	-DHAVE_TLS_EXITCODE=0 \
	-DHAVE_GETADDRINFO=1 \
	-DRT_LIBRARY=ws2_32 \
	-DZLIB_LOCAL_LIBRARIES="$zl/libz.a" \
	-DZLIB_LOCAL_INCLUDE_DIRS="$zl/include" \
	-DCMAKE_RUNTIME_OUTPUT_DIRECTORY="$cm/bin" \
	-DCMAKE_ARCHIVE_OUTPUT_DIRECTORY="$cm/lib" \
	-DCMAKE_LIBRARY_OUTPUT_DIRECTORY="$cm/lib" >"$out/configure.log" 2>&1 || { tail -30 "$out/configure.log" >&2; exit 1; }

echo "== build (objects and static libraries; the .exe files link as a check that every symbol resolves)"
make -C "$cm" -j"$jobs" login-server char-server map-server 2>&1 | grep -E 'error|Linking|Built target' || true
[ -f "$cm/bin/map-server.exe" ] || { echo "the map server did not build" >&2; exit 1; }

# no MinGW runtime DLL (libstdc++-6, libgcc_s_seh-1, libwinpthread-1) may be needed: everything static but Windows'
static=(-static -static-libgcc -static-libstdc++)

echo "== libnostalre-sqlite.dll"
# the same definitions as upstream's 3rdparty/sqlite/CMakeLists.txt; SQLite's API stays exported (all symbols)
$T-gcc -shared -O2 \
	-DSQLITE_DQS=3 -DSQLITE_THREADSAFE=1 -DSQLITE_DEFAULT_WAL_SYNCHRONOUS=1 \
	-DSQLITE_OMIT_LOAD_EXTENSION -DSQLITE_OMIT_DEPRECATED \
	-DSQLITE_API='__declspec(dllexport)' \
	"$RATHENA/3rdparty/sqlite/sqlite3.c" "$WIN_DIR/servers/win_env.c" \
	"${static[@]}" \
	-Wl,--out-implib,"$lib/libnostalre-sqlite.dll.a" \
	-o "$lib/libnostalre-sqlite.dll"

inc=( -I"$RATHENA/src" -I"$cm/src" -I"$RATHENA/3rdparty/libconfig" -I"$RATHENA/3rdparty/yaml-cpp/include" \
	-I"$RATHENA/3rdparty/rapidyaml/src" -I"$RATHENA/3rdparty/rapidyaml/ext/c4core/src" )

for server in login char map; do
	echo "== libnostalre-$server.dll"
	dir="$cm/src/$server/CMakeFiles/$server-server.dir"
	# the libraries the executable linked, as CMake wrote them (static archives; sqlite3 swapped for ours)
	libs=()
	for word in $(tr -d '"' < "$dir/linkLibs.rsp"); do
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
	while IFS= read -r -d '' o; do objs+=("$o"); done < <(find "$dir" -name '*.obj' -print0 | sort -z)

	$T-g++ -std=c++17 -O2 -DRA_EMBEDDED -DRA_ENTRY_NAME="$server" -DPACKETVER="$PACKETVER" "${inc[@]}" \
		-c "$IOS_DIR/servers/entry.cpp" -o "$obj/entry-$server.o"
	$T-gcc -O2 -c "$IOS_DIR/servers/entry_main.c" -o "$obj/entry_main-$server.o"
	extra=()
	exports=("nostalre_${server}_main" "nostalre_${server}_shutdown" "nostalre_${server}_running")
	if [ "$server" = map ]; then
		# map_save.cpp / map_compare.cpp / map_walk.cpp touch the server's structures: compiled with the server's own
		# flags (CMake's @includes_CXX.rsp is relative to the map server's build folder)
		flags_make="$dir/flags.make"
		for f in map_save map_compare map_walk; do
			# shellcheck disable=SC2046
			(cd "$cm/src/map" && $T-g++ $(sed -n 's/^CXX_DEFINES = //p; s/^CXX_INCLUDES = //p; s/^CXX_FLAGS = //p' "$flags_make") \
				-c "$IOS_DIR/servers/$f.cpp" -o "$obj/$f.o")
			extra+=("$obj/$f.o")
		done
		for s in save_all saved compare compared matchup matchedup stat_preview stat_previewed set_autoloot set_autoloot_filter walk walk_retargets; do
			exports+=("nostalre_map_$s")
		done
	fi
	{ echo "LIBRARY libnostalre-$server.dll"; echo "EXPORTS"; printf '    %s\n' "${exports[@]}"; } > "$obj/$server.def"

	$T-g++ -shared \
		"$obj/entry-$server.o" "$obj/entry_main-$server.o" ${extra[@]+"${extra[@]}"} "${objs[@]}" \
		-Wl,--start-group "${libs[@]}" -Wl,--end-group \
		"$obj/$server.def" \
		"$lib/libnostalre-sqlite.dll.a" \
		"${static[@]}" -lws2_32 -lwinmm -lmswsock \
		-s -Wl,--gc-sections -Wl,--no-undefined \
		-Wl,--out-implib,"$lib/libnostalre-$server.dll.a" \
		-o "$lib/libnostalre-$server.dll"
	# d35: never a private SQLite in a server (two copies in one process corrupt the save): all from libnostalre-sqlite
	dump="$($T-objdump -p "$lib/libnostalre-$server.dll")"
	imported=$(awk '/DLL Name: libnostalre-sqlite.dll/{f=1;next} /DLL Name:/{f=0} f && /sqlite3_/' <<<"$dump" | grep -c sqlite3_ || true)
	# (the sqlite3_* names nm lists are the import thunks; SQLite's own code is sqlite3Vdbe*/sqlite3Btree*/...)
	defined=$($T-nm "$lib/libnostalre-$server.dll" 2>/dev/null | grep -cE ' [Tt] sqlite3(VdbeExec|BtreeOpen|PagerOpen)$' || true)
	if [ "$defined" != 0 ] || [ "$imported" = 0 ]; then
		echo "FATAL: libnostalre-$server.dll has its own SQLite ($defined defined, $imported imported)" >&2
		exit 1
	fi
	echo "sqlite: $imported symbols from libnostalre-sqlite.dll, none of its own"
	echo "exported: $(awk '/\[Ordinal\/Name Pointer\] Table/{f=1;next} f && NF==0{f=0} f && $NF!="Name"{print $NF}' <<<"$dump" | tr '\n' ' ')"
	echo "imports: $(grep 'DLL Name' <<<"$dump" | awk '{print $3}' | tr '\n' ' ')"
done
# a friend's PC has Windows' own DLLs and the UCRT (Windows 10+), nothing else: no MinGW runtime DLL may be imported
if $T-objdump -p "$lib"/*.dll | grep -iE 'DLL Name: (libstdc\+\+|libgcc|libwinpthread|zlib|VCRUNTIME|MSVCP)'; then
	echo "a DLL imports a runtime DLL that does not ship" >&2; exit 1
fi
ls -la "$lib"
echo "Built: $lib"
