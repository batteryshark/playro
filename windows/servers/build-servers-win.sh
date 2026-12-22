#!/usr/bin/env bash
set -euo pipefail

WIN_DIR="$(cd "$(dirname "$0")/.." && pwd)"
# Reuse Rust from the Windows user profile if CARGO_HOME/RUSTUP_HOME were not set externally
if [ -n "${USERPROFILE:-}" ] && command -v cygpath >/dev/null 2>&1; then
	WIN_HOME="$(cygpath -u "$USERPROFILE")"
	[ -d "$WIN_HOME/.cargo" ] && export CARGO_HOME="${CARGO_HOME:-$WIN_HOME/.cargo}"
	[ -d "$WIN_HOME/.rustup" ] && export RUSTUP_HOME="${RUSTUP_HOME:-$WIN_HOME/.rustup}"
fi
source "$WIN_DIR/../ios/scripts/common.sh"

RATHENA="${PLAYRO_WIN_RATHENA:-$RATHENA}"
if command -v x86_64-w64-mingw32-g++ >/dev/null 2>&1; then
	T=x86_64-w64-mingw32
elif command -v g++ >/dev/null 2>&1; then
	T=""
else
	echo "no g++ found: install mingw-w64-x86_64-gcc in MSYS2" >&2
	exit 1
fi
tool() {
	local name="$1"
	if [ -n "$T" ] && command -v "$T-$name" >/dev/null 2>&1; then
		printf '%s\n' "$T-$name"
	else
		printf '%s\n' "$name"
	fi
}
CC="$(tool gcc)"
CXX="$(tool g++)"
AR="$(tool ar)"
OBJDUMP="$(tool objdump)"
NM="$(tool nm)"
command -v "$AR" >/dev/null 2>&1 || { echo "ar not found: install mingw-w64-x86_64-binutils in MSYS2" >&2; exit 1; }

out="$BUILD/windows/servers"
cm="$out/cmake"
obj="$out/obj"
lib="$out/lib"
zl="$out/zlib"
mkdir -p "$cm" "$obj" "$lib"
jobs="$(nproc 2>/dev/null || echo 4)"

# --- zlib (static, from ZLIB_TARBALL, local source in rAthena, or download)
if [ ! -f "$zl/libz.a" ]; then
	echo "== zlib"
	rm -rf "$zl/src" "$zl/include" && mkdir -p "$zl/src" "$zl/include"
	if [ -n "${ZLIB_TARBALL:-}" ] && [ -f "${ZLIB_TARBALL:-}" ]; then
		tar -xzf "$ZLIB_TARBALL" -C "$zl/src" --strip-components=1
	elif [ -f "$RATHENA/3rdparty/zlib/zlib.h" ] && [ -f "$RATHENA/3rdparty/zlib/adler32.c" ]; then
		cp -R "$RATHENA/3rdparty/zlib/." "$zl/src/"
	else
		mkdir -p "$zl/dl"
		tarball="$zl/dl/zlib.tar.gz"
		curl -fsSL "https://www.zlib.net/current/zlib.tar.gz" -o "$tarball" || \
		curl -fsSL "https://github.com/madler/zlib/archive/refs/heads/develop.tar.gz" -o "$tarball"
		tar -xzf "$tarball" -C "$zl/src" --strip-components=1
	fi
	for f in adler32 compress crc32 deflate gzclose gzlib gzread gzwrite infback inffast inflate inftrees trees uncompr zutil; do
		[ -f "$zl/src/$f.c" ] && "$CC" -O2 -c "$zl/src/$f.c" -o "$zl/$f.o"
	done
	"$AR" rcs "$zl/libz.a" "$zl"/*.o
	cp "$zl/src/zlib.h" "$zl/src/zconf.h" "$zl/include/"
fi

flags="-DRA_EMBEDDED -D_POSIX_THREAD_SAFE_FUNCTIONS=200112L"
echo "== configure (Windows x86_64, mingw-w64 $("$CC" -dumpversion))"
if command -v mingw32-make >/dev/null 2>&1; then
	MAKE_CMD=mingw32-make
	CMAKE_GEN="MinGW Makefiles"
else
	MAKE_CMD=make
	CMAKE_GEN="MSYS Makefiles"
fi
export MINGW_CC="$CC" MINGW_CXX="$CXX" MINGW_WINDRES="$(tool windres)"
cmake -S "$RATHENA" -B "$cm" -G "$CMAKE_GEN" -DCMAKE_MAKE_PROGRAM="$(command -v "$MAKE_CMD")" \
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

echo "== build (login-server, char-server, map-server)"
"$MAKE_CMD" -C "$cm" -j"$jobs" login-server char-server map-server 2>&1 | grep -E 'error|Linking|Built target' || true
[ -f "$cm/bin/map-server.exe" ] || { echo "map-server.exe did not build; check $out/configure.log" >&2; exit 1; }

static=(-static -static-libgcc -static-libstdc++)

echo "== libnostalre-sqlite.dll"
"$CC" -shared -O2 \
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
	libs=()
	for a in "$cm/lib"/*.a; do
		[ -f "$a" ] || continue
		case "$(basename "$a")" in
			*sqlite3*.a) continue ;;
		esac
		libs+=("$a")
	done
	if [ -f "$zl/libz.a" ]; then
		libs+=("$zl/libz.a")
	fi

	"$CXX" -std=c++17 -O2 -DRA_EMBEDDED -DRA_ENTRY_NAME="$server" ${PACKETVER:+-DPACKETVER="$PACKETVER"} "${inc[@]}" \
		-c "$WIN_DIR/../ios/servers/entry.cpp" -o "$obj/entry-$server.o"
	"$CC" -O2 -c "$WIN_DIR/../ios/servers/entry_main.c" -o "$obj/entry_main-$server.o"
	extra=()
	exports=("nostalre_${server}_main" "nostalre_${server}_shutdown" "nostalre_${server}_running")
	if [ "$server" = map ]; then
		for f in map_save map_compare map_walk; do
			if [ -f "$WIN_DIR/../ios/servers/$f.cpp" ]; then
				"$CXX" -std=c++17 -O2 -DRA_EMBEDDED -DRA_SQLITE ${PACKETVER:+-DPACKETVER="$PACKETVER"} "${inc[@]}" \
					-c "$WIN_DIR/../ios/servers/$f.cpp" -o "$obj/$f.o"
				extra+=("$obj/$f.o")
			fi
		done
		for s in save_all saved compare compared matchup matchedup stat_preview stat_previewed set_autoloot set_autoloot_filter walk walk_retargets; do
			exports+=("nostalre_map_$s")
		done
	fi
	{ echo "LIBRARY libnostalre-$server.dll"; echo "EXPORTS"; printf '  %s\n' "${exports[@]}"; } > "$obj/$server.def"

	objs=()
	while IFS= read -r -d '' o; do objs+=("$o"); done < <(find "$dir" -name '*.obj' -print0 | sort -z)

	"$CXX" -shared \
		"$obj/entry-$server.o" "$obj/entry_main-$server.o" ${extra[@]+"${extra[@]}"} "${objs[@]}" \
		-Wl,--start-group "${libs[@]}" -Wl,--end-group \
		"$obj/$server.def" \
		"$lib/libnostalre-sqlite.dll.a" \
		"${static[@]}" -lws2_32 -lwinmm -lmswsock \
		-s -Wl,--gc-sections -Wl,--no-undefined \
		-Wl,--out-implib,"$lib/libnostalre-$server.dll.a" \
		-o "$lib/libnostalre-$server.dll"

	dump="$("$OBJDUMP" -p "$lib/libnostalre-$server.dll")"
	imported=$(awk '/DLL Name: libnostalre-sqlite.dll/{f=1;next} /DLL Name:/{f=0} f && /sqlite3_/' <<<"$dump" | grep -c sqlite3_ || true)
	defined=$("$NM" "$lib/libnostalre-$server.dll" 2>/dev/null | grep -cE ' [Tt] sqlite3(VdbeExec|BtreeOpen|PagerOpen)$' || true)
	if [ "$defined" != 0 ] || [ "$imported" = 0 ]; then
		echo "FATAL: libnostalre-$server.dll SQLite symbol check failed ($defined defined, $imported imported)" >&2
		exit 1
	fi
done

echo "Built server DLLs in: $lib"
