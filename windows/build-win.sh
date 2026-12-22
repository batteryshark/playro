#!/usr/bin/env bash
set -euo pipefail

WIN_DIR="$(cd "$(dirname "$0")" && pwd)"
if [ -n "${USERPROFILE:-}" ] && command -v cygpath >/dev/null 2>&1; then
	WIN_HOME="$(cygpath -u "$USERPROFILE")"
	[ -d "$WIN_HOME/.cargo" ] && export CARGO_HOME="${CARGO_HOME:-$WIN_HOME/.cargo}"
	[ -d "$WIN_HOME/.rustup" ] && export RUSTUP_HOME="${RUSTUP_HOME:-$WIN_HOME/.rustup}"
fi
source "$WIN_DIR/../ios/scripts/common.sh"
[ -n "${CARGO_HOME:-}" ] && [ -d "$CARGO_HOME/bin" ] && export PATH="$CARGO_HOME/bin:$PATH"

OUT="$BUILD/windows"
PKG="${NOSTALRE_WIN_OUT:-$OUT/PlayRO}"
ZIP="${NOSTALRE_WIN_ZIP:-$OUT/PlayRO-windows.zip}"
LIBS="$OUT/servers/lib"
TRIPLE=x86_64-pc-windows-gnu
if command -v x86_64-w64-mingw32-windres >/dev/null 2>&1; then WINDRES=x86_64-w64-mingw32-windres; else WINDRES=windres; fi
if command -v x86_64-w64-mingw32-strip >/dev/null 2>&1; then STRIP=x86_64-w64-mingw32-strip; else STRIP=strip; fi
if command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then MINGW_CC=x86_64-w64-mingw32-gcc; MINGW_CXX=x86_64-w64-mingw32-g++; MINGW_AR=x86_64-w64-mingw32-ar; else MINGW_CC=gcc; MINGW_CXX=g++; MINGW_AR=ar; fi
LOGIN_PORT=26900 CHAR_PORT=26121 MAP_PORT=25121
step="${1:-all}"
mkdir -p "$OUT"

do_servers() {
	"$WIN_DIR/servers/build-servers-win.sh"
}

do_res() {
	local res="$OUT/res"
	mkdir -p "$res"
	if [ ! -f "$res/PlayRO.ico" ] || [ "$IOS_DIR/assets/app-icon-source.png" -nt "$res/PlayRO.ico" ]; then
		python3 - "$IOS_DIR/assets/app-icon-source.png" "$res/PlayRO.ico" <<'EOF'
import struct, sys, zlib

src_path, ico_path = sys.argv[1], sys.argv[2]

def make_png_rgba(w, h, rgba_bytes):
    def chunk(tag, data):
        crc = zlib.crc32(tag + data) & 0xffffffff
        return struct.pack('>I', len(data)) + tag + data + struct.pack('>I', crc)
    raw = bytearray()
    stride = w * 4
    for y in range(h):
        raw.append(0)
        raw.extend(rgba_bytes[y * stride:(y + 1) * stride])
    ihdr = struct.pack('>IIBBBBB', w, h, 8, 6, 0, 0, 0)
    return b'\x89PNG\r\n\x1a\n' + chunk(b'IHDR', ihdr) + chunk(b'IDAT', zlib.compress(bytes(raw), 6)) + chunk(b'IEND', b'')

def png_to_rgba(path):
    raw_file = open(path, 'rb').read()
    assert raw_file[:8] == b'\x89PNG\r\n\x1a\n'
    pos = 8
    w = h = bit_depth = color_type = interlace = None
    idat = bytearray()
    while pos < len(raw_file):
        length, ctype = struct.unpack('>I4s', raw_file[pos:pos+8])
        chunk = raw_file[pos+8:pos+8+length]
        pos += 12 + length
        if ctype == b'IHDR':
            w, h, bit_depth, color_type, _, _, interlace = struct.unpack('>IIBBBBB', chunk)
        elif ctype == b'IDAT':
            idat.extend(chunk)
        elif ctype == b'IEND':
            break
    assert bit_depth == 8 and interlace == 0 and color_type in (2, 6), f"Unsupported PNG format: {(w, h, bit_depth, color_type, interlace)}"
    bpp = 3 if color_type == 2 else 4
    stride = w * bpp
    decompressed = zlib.decompress(bytes(idat))
    assert len(decompressed) == h * (1 + stride)
    prev = bytearray(stride)
    rgba = bytearray(w * h * 4)
    out_i = 0
    for y in range(h):
        row_start = y * (1 + stride)
        flt = decompressed[row_start]
        cur = bytearray(decompressed[row_start + 1 : row_start + 1 + stride])
        if flt == 1:
            for i in range(bpp, stride):
                cur[i] = (cur[i] + cur[i - bpp]) & 0xff
        elif flt == 2:
            for i in range(stride):
                cur[i] = (cur[i] + prev[i]) & 0xff
        elif flt == 3:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                cur[i] = (cur[i] + ((a + b) >> 1)) & 0xff
        elif flt == 4:
            for i in range(stride):
                a = cur[i - bpp] if i >= bpp else 0
                b = prev[i]
                c = prev[i - bpp] if i >= bpp else 0
                p = a + b - c
                pa = abs(p - a)
                pb = abs(p - b)
                pc = abs(p - c)
                pr = a if (pa <= pb and pa <= pc) else (b if pb <= pc else c)
                cur[i] = (cur[i] + pr) & 0xff
        elif flt != 0:
            raise ValueError(f"Unknown PNG filter: {flt}")
        prev = cur
        if color_type == 2:
            for x in range(w):
                si = x * 3
                rgba[out_i:out_i+4] = bytes((cur[si], cur[si+1], cur[si+2], 255))
                out_i += 4
        else:
            rgba[out_i:out_i + w * 4] = cur
            out_i += w * 4
    return w, h, bytes(rgba)

try:
    from PIL import Image
    im = Image.open(src_path).convert('RGBA')
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = []
    for s in sizes:
        resized = im.resize((s, s), Image.Resampling.LANCZOS)
        import io
        buf = io.BytesIO()
        resized.save(buf, format='PNG')
        pngs.append((s, buf.getvalue()))
except Exception:
    sw, sh, src_rgba = png_to_rgba(src_path)
    sizes = [16, 24, 32, 48, 64, 128, 256]
    pngs = []
    def resize_smooth(rgba_in, w_in, h_in, w_out, h_out):
        out = bytearray(w_out * h_out * 4)
        for y in range(h_out):
            y0 = (y * h_in) / h_out
            y1 = ((y + 1) * h_in) / h_out
            iy0 = int(y0)
            iy1 = min(h_in - 1, int(y1))
            for x in range(w_out):
                x0 = (x * w_in) / w_out
                x1 = ((x + 1) * w_in) / w_out
                ix0 = int(x0)
                ix1 = min(w_in - 1, int(x1))
                r = g = b = a = wsum = 0.0
                for sy in range(iy0, iy1 + 1):
                    wy = max(0.0, min(y1, sy + 1.0) - max(y0, float(sy)))
                    if wy <= 0.0:
                        continue
                    for sx in range(ix0, ix1 + 1):
                        wx = max(0.0, min(x1, sx + 1.0) - max(x0, float(sx)))
                        w = wx * wy
                        if w <= 0.0:
                            continue
                        idx = (sy * w_in + sx) * 4
                        pa = (rgba_in[idx + 3] / 255.0) * w
                        r += rgba_in[idx] * pa
                        g += rgba_in[idx + 1] * pa
                        b += rgba_in[idx + 2] * pa
                        a += rgba_in[idx + 3] * w
                        wsum += w
                if wsum > 0.0:
                    di = (y * w_out + x) * 4
                    avg_a = a / wsum
                    if avg_a > 0.0:
                        inv = 255.0 / a
                        out[di] = max(0, min(255, round(r * inv)))
                        out[di + 1] = max(0, min(255, round(g * inv)))
                        out[di + 2] = max(0, min(255, round(b * inv)))
                    out[di + 3] = max(0, min(255, round(avg_a)))
        return bytes(out)

    for s in sizes:
        resized_rgba = resize_smooth(src_rgba, sw, sh, s, s)
        pngs.append((s, make_png_rgba(s, s, resized_rgba)))

head = struct.pack('<HHH', 0, 1, len(pngs))
off = 6 + 16 * len(pngs)
dirs = bytearray()
blobs = bytearray()
for s, p in pngs:
    w_byte = 0 if s >= 256 else s
    h_byte = 0 if s >= 256 else s
    dirs.extend(struct.pack('<BBBBHHII', w_byte, h_byte, 0, 0, 1, 32, len(p), off))
    blobs.extend(p)
    off += len(p)

with open(ico_path, 'wb') as f:
    f.write(head + bytes(dirs) + bytes(blobs))
EOF
	fi

	cat > "$res/PlayRO.rc" <<EOF
1 ICON "PlayRO.ico"
1 VERSIONINFO
FILEVERSION 0,1,0,0
PRODUCTVERSION 0,1,0,0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904b0"
    BEGIN
      VALUE "CompanyName", "PlayRO"
      VALUE "FileDescription", "PlayRO"
      VALUE "FileVersion", "${PLAYRO_BUILD:-dev}"
      VALUE "InternalName", "PlayRO"
      VALUE "LegalCopyright", "nostalRE (Apache 2.0), rAthena (GPLv3)"
      VALUE "OriginalFilename", "PlayRO.exe"
      VALUE "ProductName", "PlayRO"
      VALUE "ProductVersion", "${PLAYRO_BUILD:-dev}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
EOF
	(cd "$res" && "$WINDRES" -O coff -i PlayRO.rc -o PlayRO.res.o)
}

do_host() {
	[ -f "$LIBS/libnostalre-map.dll.a" ] || { echo "Run servers step first" >&2; exit 1; }
	do_res
	cd "$WIN_DIR/host"
	CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$MINGW_CC" \
	CC_x86_64_pc_windows_gnu="$MINGW_CC" CXX_x86_64_pc_windows_gnu="$MINGW_CXX" AR="$MINGW_AR" AR_x86_64_pc_windows_gnu="$MINGW_AR" \
	NOSTALRE_SERVER_LIBS="$LIBS" NOSTALRE_WIN_RES="$OUT/res/PlayRO.res.o" CARGO_TARGET_DIR="$OUT/cargo" \
		cargo build --release --target "$TRIPLE"
	ls -la "$OUT/cargo/$TRIPLE/release/PlayRO.exe"
}

server_data() {
	local data="$OUT/server-data"
	if [ ! -f "$data/ragnarok.db" ]; then
		echo "== preparing server data"
		rm -rf "$data"
		mkdir -p "$data/stage"
		for sub in conf db npc; do
			[ -d "$RATHENA/$sub" ] && cp -R "$RATHENA/$sub" "$data/stage/"
		done
		for tmpl in "$data/stage/conf/import-tmpl" "$data/stage/conf/msg_conf/import-tmpl" "$data/stage/db/import-tmpl"; do
			if [ -d "$tmpl" ] && [ ! -d "${tmpl%-tmpl}" ]; then
				cp -R "$tmpl" "${tmpl%-tmpl}"
			fi
		done
		local sql="$RATHENA/sql-files"
		python3 -I "$RATHENA/tools/mysql2sqlite.py" \
			"$sql/main.sql" "$sql/logs.sql" "$sql/web.sql" "$sql/roulette_default_data.sql" \
			| sqlite3 -bail "$data/ragnarok.db" >/dev/null
	fi
}

do_package() {
	local exe="$OUT/cargo/$TRIPLE/release/PlayRO.exe"
	[ -f "$exe" ] || { echo "Run host step first" >&2; exit 1; }
	server_data
	local data="$OUT/server-data"
	echo "== packaging $PKG"
	rm -rf "$PKG"
	mkdir -p "$PKG/server"
	"$STRIP" --strip-debug -o "$PKG/PlayRO.exe" "$exe"
	cp "$LIBS"/libnostalre-{login,char,map,sqlite}.dll "$PKG/"
	local server="$PKG/server"
	cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$server/"
	cp "$data/ragnarok.db" "$server/ragnarok.db"
	cp -R "$PROJECT/ios/server-data/npc/." "$server/npc/"
	cat "$PROJECT/ios/server-data/map_conf.append.txt" >> "$server/conf/import/map_conf.txt"
	cat "$PROJECT/ios/server-data/scripts_custom.append.txt" >> "$server/npc/scripts_custom.conf"
	cat "$PROJECT/ios/server-data/battle_conf.append.txt" >> "$server/conf/import/battle_conf.txt"
	cat "$PROJECT/ios/server-data/packet_conf.append.txt" >> "$server/conf/import/packet_conf.txt"
	cat "$PROJECT/ios/server-data/db/import/map_index.append.txt" >> "$server/db/import/map_index.txt"
	cp "$PROJECT/ios/server-data/db/import/map_cache.dat" "$server/db/import/map_cache.dat"
	for f in quest_db.yml achievement_db.yml item_db.yml; do
		if [ -f "$PROJECT/ios/server-data/db/import/$f" ]; then cp "$PROJECT/ios/server-data/db/import/$f" "$server/db/import/$f"; fi
	done
	printf '// PlayRO Windows: loopback only\nlogin_port: %s\nbind_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" >> "$server/conf/import/login_conf.txt"
	printf '// PlayRO Windows: loopback only\nlogin_port: %s\nchar_port: %s\nbind_ip: 127.0.0.1\nlogin_ip: 127.0.0.1\nchar_ip: 127.0.0.1\n' \
		"$LOGIN_PORT" "$CHAR_PORT" >> "$server/conf/import/char_conf.txt"
	printf '// PlayRO Windows: loopback only\nchar_port: %s\nmap_port: %s\nbind_ip: 127.0.0.1\nchar_ip: 127.0.0.1\nmap_ip: 127.0.0.1\nautosave_time: 60\n' \
		"$CHAR_PORT" "$MAP_PORT" >> "$server/conf/import/map_conf.txt"

	local english="$BUILD/english/game-data/data"
	if [ -d "$english" ]; then
		mkdir -p "$PKG/english"
		cp -R "$english" "$PKG/english/data"
	fi
	mkdir -p "$PKG/hud"
	cp "$IOS_DIR"/assets/hud/*.png "$PKG/hud/"
	copy_extra_data "$PKG"

	cat > "$PKG/README.txt" <<EOF
PlayRO for Windows (64-bit Windows 10 or 11)
Run PlayRO.exe from this folder.
Place your game files in a PlayRO folder beside PlayRO.exe or select the folder on first launch.
EOF
	echo "Packaged: $PKG"
}

do_zip() {
	[ -f "$PKG/PlayRO.exe" ] || { echo "Run package step first" >&2; exit 1; }
	python3 -I "$WIN_DIR/make-zip.py" "$PKG" "$ZIP" PlayRO
}

case "$step" in
	servers) do_servers ;;
	host) do_host ;;
	package) do_package ;;
	zip) do_zip ;;
	all) do_servers; do_host; do_package; do_zip ;;
	*) echo "unknown step: $step" >&2; exit 2 ;;
esac
