#!/bin/zsh
set -euo pipefail
cd "${0:A:h}/.."
export PATH="$HOME/.cargo/bin:$PATH"

version=${ORIGINS_DESK_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
version=${version#v}
bundle_id=${BUNDLE_ID:-com.matteomurgida.originsdesk}
build_number=${BUILD_NUMBER:-1}
min_macos=${MIN_MACOS:-11.0}
out_dir=${OUT_DIR:-target/appstore}
app="$out_dir/Origins Desk.app"
pkg="$out_dir/Origins-Desk-${version}-${build_number}.pkg"

app_identity=${APP_SIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Distribution: [^"]*\)".*/\1/p' | head -n 1 || true)}
if [[ -z "$app_identity" ]]; then
  app_identity=$(security find-identity -v -p codesigning | sed -n 's/.*"\(3rd Party Mac Developer Application: [^"]*\)".*/\1/p' | head -n 1 || true)
fi
if [[ -z "$app_identity" ]]; then
  echo "Error: No 'Apple Distribution' or '3rd Party Mac Developer Application' signing identity found in Keychain." >&2
  exit 1
fi

installer_identity=${INSTALLER_SIGN_IDENTITY:-$(security find-identity -v -p basic | sed -n 's/.*"\(3rd Party Mac Developer Installer: [^"]*\)".*/\1/p' | head -n 1 || true)}
if [[ -z "$installer_identity" ]]; then
  installer_identity=$(security find-identity -v -p basic | sed -n 's/.*"\(Mac Installer Distribution: [^"]*\)".*/\1/p' | head -n 1 || true)
fi

echo "==> Building universal Mac App Store binary (v${version}, build ${build_number}, min macOS ${min_macos})"
export MACOSX_DEPLOYMENT_TARGET="$min_macos"
cargo build --locked --release --features app-store --target aarch64-apple-darwin
cargo build --locked --release --features app-store --target x86_64-apple-darwin

mkdir -p "$out_dir"
universal_bin="$out_dir/origins-desk-universal"
lipo -create \
  target/aarch64-apple-darwin/release/origins-desk \
  target/x86_64-apple-darwin/release/origins-desk \
  -output "$universal_bin"
chmod +x "$universal_bin"

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$universal_bin" "$app/Contents/MacOS/origins-desk"
cp Desk.icns assets/Montserrat-OFL.txt macos/PrivacyInfo.xcprivacy "$app/Contents/Resources/"

cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Origins Desk</string>
  <key>CFBundleDisplayName</key>
  <string>Origins Desk</string>
  <key>CFBundleIdentifier</key>
  <string>${bundle_id}</string>
  <key>CFBundleExecutable</key>
  <string>origins-desk</string>
  <key>CFBundleIconFile</key>
  <string>Desk.icns</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${version}</string>
  <key>CFBundleVersion</key>
  <string>${build_number}</string>
  <key>LSApplicationCategoryType</key>
  <string>public.app-category.games</string>
  <key>LSMinimumSystemVersion</key>
  <string>${min_macos}</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>ITSAppUsesNonExemptEncryption</key>
  <false/>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright © 2026 Matteo Murgida. Unofficial fan-made companion.</string>
</dict>
</plist>
PLIST

entitlements="$out_dir/Entitlements-AppStore.generated.plist"
cp macos/Entitlements-AppStore.plist "$entitlements"

if [[ -n "${PROVISIONING_PROFILE:-}" ]]; then
  echo "==> Embedding provisioning profile: $PROVISIONING_PROFILE"
  cp "$PROVISIONING_PROFILE" "$app/Contents/embedded.provisionprofile"
  profile_plist="$out_dir/profile.plist"
  security cms -D -i "$PROVISIONING_PROFILE" > "$profile_plist"
  profile_app_id=$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.application-identifier' "$profile_plist")
  profile_team_id=$(/usr/libexec/PlistBuddy -c 'Print :Entitlements:com.apple.developer.team-identifier' "$profile_plist")
  /usr/libexec/PlistBuddy -c "Add :com.apple.application-identifier string $profile_app_id" "$entitlements"
  /usr/libexec/PlistBuddy -c "Add :com.apple.developer.team-identifier string $profile_team_id" "$entitlements"
  rm -f "$profile_plist"
else
  echo "Note: PROVISIONING_PROFILE not set. Set PROVISIONING_PROFILE=/path/to/profile.provisionprofile before uploading to App Store Connect."
fi

xattr -cr "$app"
echo "==> Signing app with: $app_identity"
codesign --force --options runtime --timestamp --entitlements "$entitlements" --sign "$app_identity" "$app/Contents/MacOS/origins-desk"
codesign --force --options runtime --timestamp --entitlements "$entitlements" --sign "$app_identity" "$app"
codesign --verify --deep --strict --verbose=2 "$app"

if [[ -n "$installer_identity" ]]; then
  echo "==> Building signed App Store installer package with: $installer_identity"
  rm -f "$pkg"
  productbuild \
    --component "$app" /Applications \
    --sign "$installer_identity" \
    "$pkg"
  pkgutil --check-signature "$pkg"
  echo ""
  echo "Ready for App Store Connect: $pkg"
  echo "Upload via Transporter.app or:"
  echo "  xcrun altool --upload-package \"$pkg\" --type macos --apiKey <KEY_ID> --apiIssuer <ISSUER_ID>"
else
  echo ""
  echo "Signed Mac App Store app created at: $app"
  echo "Skipped .pkg creation: no '3rd Party Mac Developer Installer' / 'Mac Installer Distribution' certificate in Keychain yet."
  echo "Once you install that certificate, re-run with PROVISIONING_PROFILE=/path/to/profile.provisionprofile to build the .pkg."
fi
