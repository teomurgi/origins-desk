#!/bin/zsh
set -eu
cd "${0:A:h}"
export PATH="$HOME/.cargo/bin:$PATH"
version=${ORIGINS_DESK_VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)}
version=${version#v}
binary=${ORIGINS_DESK_BINARY:-target/release/origins-desk}
if [[ -z ${ORIGINS_DESK_BINARY:-} ]]; then
  cargo build --locked --release
fi
app="Origins Desk.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Desk.icns assets/Montserrat-OFL.txt "$app/Contents/Resources/"
cp "$binary" "$app/Contents/MacOS/"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Origins Desk</string>
<key>CFBundleIdentifier</key><string>local.originsdesk.app</string>
<key>CFBundleExecutable</key><string>origins-desk</string>
<key>CFBundleIconFile</key><string>Desk.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>${version}</string>
<key>CFBundleVersion</key><string>${version}</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app"
