#!/usr/bin/env bash
#
# Builds the release iPhone app (dev.tbird.echo) for TestFlight:
#
#   ECHO_IOS_TEAM=<team id> mise run echo:ios:testflight [--upload]
#
# It regenerates the Xcode project under the release identity, archives a release build
# (web app built in), and exports an App Store Connect IPA to target/ios-testflight/.
# With --upload the export goes straight to App Store Connect instead, where it appears
# under TestFlight once Apple has processed it. Uploading needs the app's record to exist
# in App Store Connect first (bundle ID dev.tbird.echo).
#
# Signing is automatic through the Apple ID Xcode is signed in to (-allowProvisioningUpdates):
# the first run registers dev.tbird.echo, dev.tbird.echo.notifications and
# group.dev.tbird.echo with their capabilities, and creates the Apple Distribution
# certificate and App Store profiles if they are missing.
#
# Version: CFBundleShortVersionString is echo's release version
# (echo/tauri.echo.release.conf.json). CFBundleVersion is the commit count of HEAD, so
# each upload from a newer commit is higher; override with ECHO_IOS_BUILD=<n>.
#
# The generated project (src-tauri/gen/apple) is left under the release identity;
# device.sh and sim.sh regenerate the dev one when they see it.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TEAM="${ECHO_IOS_TEAM:-}"
UPLOAD=0
[[ "${1:-}" == "--upload" ]] && UPLOAD=1
BUNDLE_ID="dev.tbird.echo"
OUT="$ROOT/target/ios-testflight"
ARCHIVE="$OUT/echo.xcarchive"
DERIVED="$ROOT/target/ios-testflight-derived"
OPTIONS="$ROOT/src-tauri/gen/apple/.tauri/cli-options-server.json"

die() {
	echo "error: $*" >&2
	exit 1
}

[[ -n "$TEAM" ]] || die "set ECHO_IOS_TEAM to your Apple developer team ID"

VERSION="$(jq -r .version "$ROOT/echo/tauri.echo.release.conf.json")"
BUILD="${ECHO_IOS_BUILD:-$(git -C "$ROOT" rev-list --count HEAD)}"
[[ "$BUILD" =~ ^[0-9]+$ ]] || die "build number must be a whole number, got '$BUILD'"
CONFIGS=(
	--config echo/tauri.echo.conf.json
	--config echo/tauri.echo.ios.conf.json
	--config echo/tauri.echo.release.conf.json
	--config "{\"bundle\":{\"iOS\":{\"bundleVersion\":\"$BUILD\"}}}"
	# The release signs in through its own scheme (echo/auth.ts); tauri.echo.ios.conf.json
	# names the dev build's.
	--config '{"plugins":{"deep-link":{"mobile":[{"scheme":["com.github.taylorbird.echo"],"appLink":false}]}}}'
)

COMMON="$(cd "$(git -C "$ROOT" rev-parse --git-common-dir)/.." && pwd)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$COMMON/target}"

echo "==> echo $VERSION ($BUILD) as $BUNDLE_ID"

# The identifier is baked into the generated project, so regenerate it (as echo:ios:init
# does) under the release identity.
cd "$ROOT"
# The project lists Externals/ as sources, so any Rust library already built there is
# added to the app as a resource at generation time (a stale debug libapp.a made the
# bundle invalid for App Store Connect). Clear the built files and keep the folders;
# the "Build Rust Code" step writes them again.
if [[ -d src-tauri/gen/apple/Externals ]]; then
	find src-tauri/gen/apple/Externals -type f -delete
fi
node echo/ios/prepare.mjs template "$BUNDLE_ID"
pnpm ios:frameworks
pnpm tauri ios init --ci "${CONFIGS[@]}"
node echo/ios/prepare.mjs icons
grep -q "PRODUCT_BUNDLE_IDENTIFIER: $BUNDLE_ID$" src-tauri/gen/apple/project.yml ||
	die "the generated project is not $BUNDLE_ID"

SHIM="$(mktemp -d)"
cat >"$SHIM/open" <<'EOF'
#!/bin/bash
for arg in "$@"; do
	case "$arg" in *Xcode* | *.xcodeproj | *.xcworkspace) exit 0 ;; esac
done
exec /usr/bin/open "$@"
EOF
chmod +x "$SHIM/open"

# As in device.sh: `tauri ios build --open` builds the web app and answers the Xcode
# project's "Build Rust Code" step; xcodebuild does the archive.
rm -f "$OPTIONS"
PATH="$SHIM:$PATH" pnpm tauri ios build --open --target aarch64 "${CONFIGS[@]}" &
CLI=$!

kill_tree() {
	local child
	for child in $(pgrep -P "$1" 2>/dev/null); do
		kill_tree "$child"
	done
	kill "$1" 2>/dev/null || true
}
trap 'kill_tree "$CLI"; rm -rf "$SHIM"' EXIT

echo "==> waiting for Tauri's CLI"
until [[ -s "$OPTIONS" ]]; do
	kill -0 "$CLI" 2>/dev/null || die "tauri exited"
	sleep 1
done

rm -rf "$OUT"
mkdir -p "$OUT"

echo "==> archiving (team $TEAM)"
xcodebuild -project "$ROOT/src-tauri/gen/apple/app.xcodeproj" -scheme app_iOS \
	-configuration release -sdk iphoneos -destination "generic/platform=iOS" \
	-derivedDataPath "$DERIVED" -archivePath "$ARCHIVE" -allowProvisioningUpdates \
	DEVELOPMENT_TEAM="$TEAM" CODE_SIGN_STYLE=Automatic ARCHS=arm64 -quiet archive

# App Store Connect rejects a bundle holding standalone libraries.
STRAY="$(find "$ARCHIVE/Products/Applications/echo.app" -maxdepth 1 \( -name '*.a' -o -name '*.dylib' \))"
[[ -z "$STRAY" ]] || die "the app bundle contains libraries App Store Connect rejects: $STRAY"

# echo signs in through its own scheme only (echo/auth.ts); Sable's must not come back.
SCHEMES="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleURLTypes' \
	"$ARCHIVE/Products/Applications/echo.app/Info.plist" | grep -E '^ +[a-z]' | tr -d ' ' | sort -u)"
[[ "$SCHEMES" == "com.github.taylorbird.echo" ]] ||
	die "the app must declare only com.github.taylorbird.echo, it declares: $SCHEMES"

DESTINATION=export
((UPLOAD)) && DESTINATION=upload
cat >"$OUT/ExportOptions.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>method</key>
	<string>app-store-connect</string>
	<key>destination</key>
	<string>$DESTINATION</string>
	<key>teamID</key>
	<string>$TEAM</string>
	<key>signingStyle</key>
	<string>automatic</string>
	<key>manageAppVersionAndBuildNumber</key>
	<false/>
	<key>uploadSymbols</key>
	<true/>
</dict>
</plist>
EOF

echo "==> exporting ($DESTINATION)"
xcodebuild -exportArchive -archivePath "$ARCHIVE" -exportPath "$OUT" \
	-exportOptionsPlist "$OUT/ExportOptions.plist" -allowProvisioningUpdates

if ((UPLOAD)); then
	echo "==> uploaded echo $VERSION ($BUILD); it shows in App Store Connect → TestFlight once processed"
	exit 0
fi

# Show what the testers' copy is signed with: push must be production, and the
# notification extension must keep its app group.
IPA="$(ls "$OUT"/*.ipa)"
UNZIP="$(mktemp -d)"
unzip -q "$IPA" -d "$UNZIP"
APP="$(ls -d "$UNZIP"/Payload/*.app)"
for bundle in "$APP" "$APP"/PlugIns/*.appex; do
	echo "==> $(basename "$bundle")"
	codesign -d --entitlements - --xml "$bundle" 2>/dev/null | plutil -p -
done
plutil -extract CFBundleShortVersionString raw -o - "$APP/Info.plist"
plutil -extract CFBundleVersion raw -o - "$APP/Info.plist"
rm -rf "$UNZIP"
echo "==> $IPA"
