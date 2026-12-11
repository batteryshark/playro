#!/usr/bin/env bash
# Signs build/app-device/nostalRE.app (package.sh device) for your own iPhone with what the Mac already
# has: the keychain's "Apple Development" identity and an existing development provisioning profile (default: the
# wildcard "iOS Team Provisioning Profile: *"). Nothing Apple-side is created or changed.
#   embedded.mobileprovision  the profile, as is
#   entitlements              application-identifier <team>.<bundle id>, the team, get-task-allow (debugging),
#                             all from the profile; nothing the profile does not grant
# Identity hashes, team ids and device ids never reach the output (redact in common.sh).
# Usage: ios/scripts/sign-device.sh     Env: NOSTALRE_PROFILE=<file.mobileprovision> (required), PLAYRO_BUNDLE_ID (common.sh)
set -euo pipefail
source "$(dirname "$0")/common.sh"

app="$BUILD/app-device/$APP_NAME.app"
[ -d "$app" ] || { echo "no $app: package.sh device first" >&2; exit 1; }
profile="${NOSTALRE_PROFILE:?set NOSTALRE_PROFILE to your development provisioning profile (.mobileprovision; BUILDING.md \"iOS\")}"
[ -f "$profile" ] || { echo "no provisioning profile at the configured path" >&2; exit 1; }
work="$BUILD/signing"
mkdir -p "$work"
chmod 700 "$work"

security cms -D -i "$profile" > "$work/profile.plist"
pb() { /usr/libexec/PlistBuddy -c "Print :$1" "$work/profile.plist"; }
team="$(pb 'Entitlements:com.apple.developer.team-identifier')"
app_id_pattern="$(pb 'Entitlements:application-identifier')"
expires="$(pb ExpirationDate)"
profile_name="$(pb Name)"
# the profile must cover this bundle id (a wildcard or the id itself)
case "$team.$BUNDLE_ID" in
	$app_id_pattern) ;;
	*) echo "the profile's app id does not cover $BUNDLE_ID" >&2; exit 1 ;;
esac
get_task_allow="$(pb 'Entitlements:get-task-allow' 2>/dev/null || echo false)"
echo "profile: \"$profile_name\", expires $expires, get-task-allow $get_task_allow" | redact

# the identity by its name, the one whose certificate the profile holds
identity=""
while IFS= read -r hash; do
	identity="$hash"
	break
done < <(security find-identity -v -p codesigning | awk '/"Apple Development:/ {print $2}')
[ -n "$identity" ] || { echo "no valid \"Apple Development\" identity in the keychain" >&2; exit 1; }
# check the profile holds that certificate (SHA-1 of each DeveloperCertificates entry)
python3 - "$work/profile.plist" "$identity" <<'EOF' || { echo "the profile does not hold the identity's certificate" >&2; exit 1; }
import hashlib, plistlib, sys
profile = plistlib.load(open(sys.argv[1], "rb"))
wanted = sys.argv[2].upper()
hashes = {hashlib.sha1(c).hexdigest().upper() for c in profile.get("DeveloperCertificates", [])}
sys.exit(0 if wanted in hashes else 1)
EOF
echo "identity: \"Apple Development\" certificate held by the profile"

cat > "$work/entitlements.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>application-identifier</key><string>$team.$BUNDLE_ID</string>
	<key>com.apple.developer.team-identifier</key><string>$team</string>
	<key>get-task-allow</key><$get_task_allow/>
</dict>
</plist>
EOF

cp "$profile" "$app/embedded.mobileprovision"
for f in "$app"/Frameworks/*.framework; do
	codesign --force --sign "$identity" --timestamp=none "$f" 2>&1 | redact
done
codesign --force --sign "$identity" --timestamp=none --entitlements "$work/entitlements.plist" "$app" 2>&1 | redact
codesign --verify --deep --strict --verbose=2 "$app" 2>&1 | redact
codesign -d --entitlements :- "$app" 2>/dev/null | redact
codesign -dvv "$app" 2>&1 | grep -E "^(Identifier|Format|Authority|Signed Time|TeamIdentifier)" | redact
echo "Signed: $app"
