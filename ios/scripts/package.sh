#!/usr/bin/env bash
# Assembles nostalRE.app for iOS from the build outputs:
#   nostalre-ios                  the executable (build-client.sh)
#   Frameworks/*.framework        the servers and their shared SQLite (build-servers.sh)
#   server/conf, db, npc          rAthena's data, as upstream's build-apk.sh packs it (tracked files + import/)
#                                 + ios/server-data (npc files loaded by conf/import/map_conf.txt)
#   server/ragnarok.db            an empty database from rAthena's schema (upstream make-db.sh's way, no accounts)
#   hud/*.png                     the iOS HUD's art (ios/assets/hud)
#   extra-data/data               extra client files (ios/assets/extra-data: Classic Payon's maps), d48
#   Info.plist                    landscape (pI: and portrait, the game's DS split), full screen, file sharing (the game folder goes into Documents)
#   Assets.car, AppIcon*.png      the app icon: ios/assets/app-icon-source.png (1024x1024, painted; design/icon/)
#                                 resampled to 1024x1024 (upscale-icon.swift), compiled by actool; its Info.plist keys merged
# then signs it ad hoc (simulator) or leaves it unsigned for a later signing step (device).
# Usage: ios/scripts/package.sh sim|device [--debug]
# Output: build/app-<target>/nostalRE.app
set -euo pipefail
source "$(dirname "$0")/common.sh"

target="${1:?usage: package.sh sim|device [--debug]}"
case "$target" in
	sim) rust_target=aarch64-apple-ios-sim; platform=iPhoneSimulator; dtplatform=iphonesimulator ;;
	device) rust_target=aarch64-apple-ios; platform=iPhoneOS; dtplatform=iphoneos ;;
	*) echo "unknown target: $target" >&2; exit 1 ;;
esac
profile=release
[ "${2:-}" = --debug ] && profile=debug

exe="$BUILD/cargo/$rust_target/$profile/nostalre-ios"
frameworks="$BUILD/servers-$target/frameworks"
app="$BUILD/app-$target/$APP_NAME.app"
data="$BUILD/server-data"
[ -x "$exe" ] || { echo "no $exe: build-client.sh $target first" >&2; exit 1; }

# --- server data (target independent, made once per server revision)
rev="$(git -C "$RATHENA" rev-parse HEAD)"
if [ "$(cat "$data/REVISION" 2>/dev/null)" != "$rev" ]; then
	echo "== server data for $rev"
	rm -rf "$data"
	mkdir -p "$data/stage"
	git -C "$RATHENA" ls-files -z conf db npc | (cd "$RATHENA" && tar --null -T - -cf -) | tar -xf - -C "$data/stage"
	# upstream scripts/common.sh server_imports: import/ folders from import-tmpl (the servers warn without them)
	for tmpl in "$data/stage/conf/import-tmpl" "$data/stage/conf/msg_conf/import-tmpl" "$data/stage/db/import-tmpl"; do
		[ -d "${tmpl%-tmpl}" ] || cp -r "$tmpl" "${tmpl%-tmpl}"
	done
	sql="$RATHENA/sql-files"
	python3 -I "$RATHENA/tools/mysql2sqlite.py" \
		"$sql/main.sql" "$sql/logs.sql" "$sql/web.sql" "$sql/roulette_default_data.sql" \
		| sqlite3 -bail "$data/ragnarok.db" >/dev/null
	echo "tables: $(sqlite3 "$data/ragnarok.db" "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table'")"
	echo "$rev" > "$data/REVISION"
fi
if [ -n "$(git -C "$RATHENA" status --porcelain -- conf db npc)" ]; then
	echo "warning: server has uncommitted conf/db/npc changes; the app packs the committed files" >&2
fi

echo "== $app"
rm -rf "$app"
mkdir -p "$app/Frameworks" "$app/server"
cp "$exe" "$app/nostalre-ios"
for f in NostalreLogin NostalreChar NostalreMap RASQLite; do
	cp -R "$frameworks/$f.framework" "$app/Frameworks/"
done
cp -R "$data/stage/conf" "$data/stage/db" "$data/stage/npc" "$app/server/"
cp "$data/ragnarok.db" "$app/server/ragnarok.db"
# iOS server data (ios/server-data): npc files added through conf/import/map_conf.txt (read first) and the bundle's
# npc/scripts_custom.conf (read last: duplicates of upstream NPCs), upstream's files unchanged
# (NOSTALRE_UPSTREAM_SERVER_DATA=1: left out, to compare with upstream's data)
if [ -z "${NOSTALRE_UPSTREAM_SERVER_DATA:-}" ]; then
	cp -R "$PROJECT/ios/server-data/npc/" "$app/server/npc/"
	cat "$PROJECT/ios/server-data/map_conf.append.txt" >> "$app/server/conf/import/map_conf.txt"
	cat "$PROJECT/ios/server-data/scripts_custom.append.txt" >> "$app/server/npc/scripts_custom.conf"
	# d28: drops on the ground (the Auto-loot setting brings them to the bag)
	cat "$PROJECT/ios/server-data/battle_conf.append.txt" >> "$app/server/conf/import/battle_conf.txt"
	# d29: no flood guard on the app's own localhost links (a resume's reconnects tripped it)
	cat "$PROJECT/ios/server-data/packet_conf.append.txt" >> "$app/server/conf/import/packet_conf.txt"
	# d48: Classic Payon's map ids and cells (db/import: map_index.txt gains rows, map_cache.dat is ours)
	cat "$PROJECT/ios/server-data/db/import/map_index.append.txt" >> "$app/server/db/import/map_index.txt"
	cp "$PROJECT/ios/server-data/db/import/map_cache.dat" "$app/server/db/import/map_cache.dat"
	# d50: quest ids our scripts add (the Satan Morroc story), read after db/re/quest_db.yml
	if [ -f "$PROJECT/ios/server-data/db/import/quest_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/quest_db.yml" "$app/server/db/import/quest_db.yml"; fi
	# mF: PlayRO's achievements (900000+, ios/scripts/playro-achievements.py), read after db/re/achievement_db.yml
	if [ -f "$PROJECT/ios/server-data/db/import/achievement_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/achievement_db.yml" "$app/server/db/import/achievement_db.yml"; fi
	# ws: the Wing Smith's wings with bonuses (Id + the fields changed), read after db/re/item_db_*.yml
	if [ -f "$PROJECT/ios/server-data/db/import/item_db.yml" ]; then cp "$PROJECT/ios/server-data/db/import/item_db.yml" "$app/server/db/import/item_db.yml"; fi
fi

# d48: the client's extra data (ios/assets/extra-data/data: the Classic Payon maps, their minimaps and table rows),
# linked by the host after the game folder's loose files
copy_extra_data "$app"

# the iOS HUD's art (d11): ios/assets/hud/*.png (design/hud-v1/scripts/make-final.sh from the imagegen originals in
# design/hud-v1/raw), read by the client from the bundle's hud/ and served as data/texture/nostalre/hud/*.png
mkdir -p "$app/hud"
cp "$IOS_DIR"/assets/hud/*.png "$app/hud/"
echo "hud art: $(ls "$app/hud" | wc -l | tr -d ' ') files"

# fe: the app's version from the build's name (PLAYRO_BUILD): d58g is 58.7, build 5807 (iOS wants
# numbers; the menu's footer says "d58g"); another name (a hand build) keeps 0.1.0 (1)
version=0.1.0 build_number=1
if [[ "${PLAYRO_BUILD:-}" =~ ^d([0-9]+)([a-z]?)$ ]]; then
	major=$((10#${BASH_REMATCH[1]})) minor=0
	[ -n "${BASH_REMATCH[2]}" ] && minor=$(( $(printf '%d' "'${BASH_REMATCH[2]}") - 96 ))
	version="$major.$minor" build_number=$(( major * 100 + minor ))
fi
echo "version $version ($build_number) from build name '${PLAYRO_BUILD:-}'"
cat > "$app/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key><string>en</string>
	<!-- d22: the name the player sees (the bundle, its id, the executable and the container keep nostalRE's) -->
	<key>CFBundleDisplayName</key><string>PlayRO</string>
	<key>CFBundleExecutable</key><string>nostalre-ios</string>
	<key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
	<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
	<key>CFBundleName</key><string>PlayRO</string>
	<key>CFBundlePackageType</key><string>APPL</string>
	<key>CFBundleShortVersionString</key><string>$version</string>
	<key>CFBundleVersion</key><string>$build_number</string>
	<key>CFBundleSupportedPlatforms</key><array><string>$platform</string></array>
	<key>DTPlatformName</key><string>$dtplatform</string>
	<key>MinimumOSVersion</key><string>$IOS_MIN</string>
	<key>LSRequiresIPhoneOS</key><true/>
	<key>UIDeviceFamily</key><array><integer>1</integer><integer>2</integer></array>
	<key>UIRequiredDeviceCapabilities</key><array><string>arm64</string><string>metal</string></array>
	<!-- fe: the launch screen while the servers start (several seconds at a first launch) in the game's dark, not
	     iOS's default white (the colour set LaunchBackground in the app's asset catalog, below) -->
	<key>UILaunchScreen</key><dict><key>UIColorName</key><string>LaunchBackground</string></dict>
	<!-- iOS 27 requires the scene lifecycle; the vendored winit makes its window in this scene (scene.rs) -->
	<key>UIApplicationSceneManifest</key>
	<dict>
		<!-- d22: TV mode: an external display gets its own non-interactive scene (iOS 27: through the scene accessory
		     the app registers, host/src/tv.rs; iOS 16-26: this configuration) -->
		<key>UIApplicationSupportsMultipleScenes</key><true/>
		<key>UISceneConfigurations</key>
		<dict>
			<key>UIWindowSceneSessionRoleApplication</key>
			<array><dict><key>UISceneConfigurationName</key><string>Default</string></dict></array>
			<key>UIWindowSceneSessionRoleExternalDisplayNonInteractive</key>
			<array><dict><key>UISceneConfigurationName</key><string>TV</string><key>UISceneDelegateClassName</key><string>NRTvSceneDelegate</string></dict></array>
		</dict>
	</dict>
	<!-- mA-4: ProMotion: the game may draw up to 120 fps (Settings > Display > Frame rate: 60 saves battery) -->
	<key>CADisableMinimumFrameDurationOnPhone</key><true/>
	<key>UIRequiresFullScreen</key><true/>
	<key>UIStatusBarHidden</key><true/>
	<key>UIViewControllerBasedStatusBarAppearance</key><false/>
	<!-- pI: upright too (the DS-style portrait layout, in the game only: the client's view controller allows it
	     there and while Settings > Display > Portrait layout is DS split; landscape everywhere else) -->
	<key>UISupportedInterfaceOrientations</key>
	<array><string>UIInterfaceOrientationLandscapeRight</string><string>UIInterfaceOrientationLandscapeLeft</string><string>UIInterfaceOrientationPortrait</string></array>
	<key>UISupportedInterfaceOrientations~ipad</key>
	<array><string>UIInterfaceOrientationLandscapeRight</string><string>UIInterfaceOrientationLandscapeLeft</string></array>
	<!-- d18: game controllers (GCController's extended gamepad) drive the game and its menus -->
	<key>GCSupportsControllerUserInteraction</key><true/>
	<key>GCSupportedGameControllers</key>
	<array><dict><key>ProfileName</key><string>ExtendedGamepad</string></dict></array>
	<key>UIFileSharingEnabled</key><true/>
	<key>NSPhotoLibraryAddUsageDescription</key><string>Photo mode saves your screenshots to Photos.</string>
	<key>LSSupportsOpeningDocumentsInPlace</key><true/>
</dict>
</plist>
EOF

# --- the app icon: an asset catalog compiled by actool for the target's platform; its Info.plist keys
# (CFBundleIcons...) merged into the app's
icon_src="$IOS_DIR/assets/app-icon-source.png"
icons="$BUILD/icon-$target"
rm -rf "$icons"
mkdir -p "$icons/Assets.xcassets/AppIcon.appiconset"
xcrun swift "$IOS_DIR/scripts/upscale-icon.swift" "$icon_src" "$icons/Assets.xcassets/AppIcon.appiconset/icon-1024.png" 1024
cat > "$icons/Assets.xcassets/Contents.json" <<'JSON'
{ "info" : { "author" : "xcode", "version" : 1 } }
JSON
# fe: the launch screen's colour (Info.plist UILaunchScreen UIColorName), near black as the game's first frames
mkdir -p "$icons/Assets.xcassets/LaunchBackground.colorset"
cat > "$icons/Assets.xcassets/LaunchBackground.colorset/Contents.json" <<'JSON'
{
  "colors" : [ { "color" : { "color-space" : "srgb", "components" : { "red" : "0.039", "green" : "0.047", "blue" : "0.078", "alpha" : "1.000" } }, "idiom" : "universal" } ],
  "info" : { "author" : "xcode", "version" : 1 }
}
JSON
cat > "$icons/Assets.xcassets/AppIcon.appiconset/Contents.json" <<'JSON'
{
  "images" : [ { "filename" : "icon-1024.png", "idiom" : "universal", "platform" : "ios", "size" : "1024x1024" } ],
  "info" : { "author" : "xcode", "version" : 1 }
}
JSON
xcrun actool "$icons/Assets.xcassets" --compile "$app" --platform "$dtplatform" \
	--minimum-deployment-target "$IOS_MIN" --target-device iphone --app-icon AppIcon \
	--output-partial-info-plist "$icons/partial.plist" --output-format human-readable-text --notices --warnings
for key in $(/usr/libexec/PlistBuddy -c Print "$icons/partial.plist" | sed -n 's/^    \([A-Za-z~]*\) = .*/\1/p'); do
	/usr/libexec/PlistBuddy -c "Delete :$key" "$app/Info.plist" 2>/dev/null || true
	plutil -extract "$key" xml1 -o "$icons/$key.xml" "$icons/partial.plist"
	plutil -insert "$key" -xml "$(cat "$icons/$key.xml")" "$app/Info.plist"
done
echo "icon: source sha256 $(shasum -a 256 "$icon_src" | cut -d' ' -f1); in the app: $(cd "$app" && ls Assets.car AppIcon* 2>/dev/null | tr '\n' ' ')"
plutil -lint "$app/Info.plist"

if [ "$target" = sim ]; then
	for f in "$app"/Frameworks/*.framework; do
		codesign --force --sign - --timestamp=none "$f"
	done
	codesign --force --sign - --timestamp=none "$app"
	codesign --verify --deep --strict --verbose=2 "$app"
else
	echo "device: left unsigned (ios/scripts/sign-device.sh signs it with your Apple Development identity and profile)"
fi
du -sh "$app"
echo "Packaged: $app"
