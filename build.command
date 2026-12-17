#!/bin/zsh
set -eu
cd "${0:A:h}"
export PATH="$HOME/.cargo/bin:$PATH"
cargo build --locked --release
app="Origins Desk.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp Desk.icns assets/Montserrat-OFL.txt "$app/Contents/Resources/"
cp target/release/origins-desk "$app/Contents/MacOS/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>Origins Desk</string>
<key>CFBundleIdentifier</key><string>local.originsdesk.app</string>
<key>CFBundleExecutable</key><string>origins-desk</string>
<key>CFBundleIconFile</key><string>Desk.icns</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
codesign --force --sign - "$app"
