#!/bin/zsh
set -euo pipefail
cd "${0:A:h}/.."
export PATH="$HOME/.cargo/bin:$PATH"

version=${ORIGINS_DESK_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
version=${version#v}
bundle_id=${BUNDLE_ID:-com.matteomurgida.originsdesk}
min_macos=${MIN_MACOS:-11.0}
out_dir=${OUT_DIR:-target/direct}
stage_dir="$out_dir/origins-desk-${version}-macos-universal"
app="$stage_dir/Origins Desk.app"
zip_path="$out_dir/origins-desk-${version}-macos-universal.zip"

identity=${CODESIGN_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: [^"]*\)".*/\1/p' | head -n 1 || true)}
if [[ -z "$identity" ]]; then
  echo "Error: No 'Developer ID Application' signing identity found in Keychain." >&2
  exit 1
fi

echo "==> Building universal direct-distribution binary (v${version}, min macOS ${min_macos})"
export MACOSX_DEPLOYMENT_TARGET="$min_macos"
cargo build --locked --release --target aarch64-apple-darwin
cargo build --locked --release --target x86_64-apple-darwin

mkdir -p "$out_dir"
universal_bin="$out_dir/origins-desk-universal"
lipo -create \
  target/aarch64-apple-darwin/release/origins-desk \
  target/x86_64-apple-darwin/release/origins-desk \
  -output "$universal_bin"
chmod +x "$universal_bin"

rm -rf "$stage_dir" "$zip_path"
mkdir -p "$stage_dir"
ORIGINS_DESK_VERSION="$version" \
ORIGINS_DESK_BUNDLE_ID="$bundle_id" \
ORIGINS_DESK_MIN_MACOS="$min_macos" \
ORIGINS_DESK_BINARY="$PWD/$universal_bin" \
ORIGINS_DESK_APP="$app" \
CODESIGN_IDENTITY="$identity" \
  zsh build.command

codesign --verify --deep --strict --verbose=2 "$app"
ditto -c -k --keepParent "$stage_dir" "$zip_path"

notarized=0
if [[ -n "${NOTARY_PROFILE:-}" ]]; then
  echo "==> Submitting to Apple notarization via keychain profile: $NOTARY_PROFILE"
  xcrun notarytool submit "$zip_path" --keychain-profile "$NOTARY_PROFILE" --wait
  notarized=1
elif [[ -n "${APPLE_NOTARY_KEY:-}" && -n "${APPLE_NOTARY_KEY_ID:-}" && -n "${APPLE_NOTARY_ISSUER_ID:-}" ]]; then
  echo "==> Submitting to Apple notarization via App Store Connect API key"
  xcrun notarytool submit "$zip_path" \
    --key "$APPLE_NOTARY_KEY" \
    --key-id "$APPLE_NOTARY_KEY_ID" \
    --issuer "$APPLE_NOTARY_ISSUER_ID" \
    --wait
  notarized=1
else
  echo "Note: Skipping notarization (set NOTARY_PROFILE or APPLE_NOTARY_KEY/APPLE_NOTARY_KEY_ID/APPLE_NOTARY_ISSUER_ID to notarize)."
fi

if [[ "$notarized" -eq 1 ]]; then
  echo "==> Stapling notarization ticket to $app"
  xcrun stapler staple "$app"
  xcrun stapler validate "$app"
  spctl --assess --type execute --verbose=4 "$app"
  rm -f "$zip_path"
  ditto -c -k --keepParent "$stage_dir" "$zip_path"
  echo "Signed, notarized, and stapled archive ready: $zip_path"
else
  echo "Signed Developer ID archive ready (not yet notarized): $zip_path"
fi
