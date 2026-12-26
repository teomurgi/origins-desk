#!/bin/zsh
set -eu
cd "${0:A:h}"
export PATH="$HOME/.cargo/bin:$PATH"
version=${ORIGINS_DESK_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
version=${version#v}
bundle_id=${ORIGINS_DESK_BUNDLE_ID:-com.matteomurgida.originsdesk}
min_macos=${ORIGINS_DESK_MIN_MACOS:-11.0}
binary=${ORIGINS_DESK_BINARY:-target/release/origins-desk}
if [[ -z ${ORIGINS_DESK_BINARY:-} ]]; then
  export MACOSX_DEPLOYMENT_TARGET="$min_macos"
  cargo build --locked --release
fi
app=${ORIGINS_DESK_APP:-Origins Desk.app}
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Desk.icns assets/Montserrat-OFL.txt macos/PrivacyInfo.xcprivacy "$app/Contents/Resources/"
cp "$binary" "$app/Contents/MacOS/origins-desk"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>Origins Desk</string>
<key>CFBundleDisplayName</key><string>Origins Desk</string>
<key>CFBundleIdentifier</key><string>${bundle_id}</string>
<key>CFBundleExecutable</key><string>origins-desk</string>
<key>CFBundleIconFile</key><string>Desk.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>LSApplicationCategoryType</key><string>public.app-category.games</string>
<key>LSMinimumSystemVersion</key><string>${min_macos}</string>
<key>NSHighResolutionCapable</key><true/>
<key>ITSAppUsesNonExemptEncryption</key><false/>
</dict></plist>
PLIST
xattr -cr "$app"
if [[ -n ${CODESIGN_IDENTITY:-} ]]; then
  codesign --force --options runtime --timestamp --entitlements macos/Entitlements-Direct.plist --sign "$CODESIGN_IDENTITY" "$app/Contents/MacOS/origins-desk"
  codesign --force --options runtime --timestamp --entitlements macos/Entitlements-Direct.plist --sign "$CODESIGN_IDENTITY" "$app"
else
  codesign --force --sign - "$app"
fi
