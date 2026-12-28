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

echo "==> Preparing App Store winit patch (removes private CGS blur APIs)"
cargo fetch --locked
winit_ver=$(python3 - <<'PY'
import tomllib
with open("Cargo.lock", "rb") as f:
    lock = tomllib.load(f)
for pkg in lock["package"]:
    if pkg["name"] == "winit":
        print(pkg["version"])
        break
PY
)
cargo_home=${CARGO_HOME:-$HOME/.cargo}
winit_src=$(ls -d "$cargo_home"/registry/src/*/winit-"$winit_ver" 2>/dev/null | head -n 1 || true)
if [[ -z "$winit_src" || ! -d "$winit_src" ]]; then
  echo "Error: Could not find winit-${winit_ver} in $cargo_home/registry/src" >&2
  exit 1
fi

mkdir -p "$out_dir"
patched_winit="$PWD/$out_dir/winit-patched"
rm -rf "$patched_winit"
cp -R "$winit_src" "$patched_winit"

python3 - "$patched_winit" <<'PY'
import sys
from pathlib import Path

root = Path(sys.argv[1])

ffi = root / "src/platform_impl/macos/ffi.rs"
ffi_text = ffi.read_text()
old_ffi = """    // Wildly used private APIs; Apple uses them for their Terminal.app.
    pub fn CGSMainConnectionID() -> *mut AnyObject;
    pub fn CGSSetWindowBackgroundBlurRadius(
        connection_id: *mut AnyObject,
        window_id: NSInteger,
        radius: i64,
    ) -> i32;
"""
assert old_ffi in ffi_text, "Expected private CGS externs in winit ffi.rs"
ffi.write_text(ffi_text.replace(old_ffi, ""))

wd = root / "src/platform_impl/macos/window_delegate.rs"
wd_text = wd.read_text()
old_blur = """    pub fn set_blur(&self, blur: bool) {
        // NOTE: in general we want to specify the blur radius, but the choice of 80
        // should be a reasonable default.
        let radius = if blur { 80 } else { 0 };
        let window_number = unsafe { self.window().windowNumber() };
        unsafe {
            ffi::CGSSetWindowBackgroundBlurRadius(
                ffi::CGSMainConnectionID(),
                window_number,
                radius,
            );
        }
    }"""
assert old_blur in wd_text, "Expected set_blur implementation in winit window_delegate.rs"
wd.write_text(wd_text.replace(old_blur, "    pub fn set_blur(&self, _blur: bool) {}"))
PY

lock_backup=$(mktemp)
cp Cargo.lock "$lock_backup"
trap 'cp "$lock_backup" Cargo.lock && rm -f "$lock_backup"' EXIT

echo "==> Building universal Mac App Store binary (v${version}, build ${build_number}, min macOS ${min_macos})"
export MACOSX_DEPLOYMENT_TARGET="$min_macos"
cargo build --release --features app-store \
  --config "patch.crates-io.winit.path=\"$patched_winit\"" \
  --target aarch64-apple-darwin
cargo build --release --features app-store \
  --config "patch.crates-io.winit.path=\"$patched_winit\"" \
  --target x86_64-apple-darwin

universal_bin="$out_dir/origins-desk-universal"
lipo -create \
  target/aarch64-apple-darwin/release/origins-desk \
  target/x86_64-apple-darwin/release/origins-desk \
  -output "$universal_bin"
chmod +x "$universal_bin"

if nm -u -arch all "$universal_bin" | grep -E "CGSMainConnectionID|CGSSetWindowBackgroundBlurRadius"; then
  echo "Error: Private CGS API symbols are still linked in $universal_bin!" >&2
  exit 1
fi
if strings "$universal_bin" | grep -E "CGSMainConnectionID|CGSSetWindowBackgroundBlurRadius"; then
  echo "Error: Private CGS API strings are still present in $universal_bin!" >&2
  exit 1
fi
echo "==> Verified: zero private CGS blur API references in universal binary"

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
