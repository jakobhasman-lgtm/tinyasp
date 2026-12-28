#!/bin/bash
# Builds "dist/Tiny Dictation.app" for this Mac. Needs Xcode Command Line Tools and Rust.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=11.0
cargo build --release

app="dist/Tiny Dictation.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/tiny-dictation "$app/Contents/MacOS/"
cp LICENSE "$app/Contents/Resources/"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Tiny Dictation</string>
  <key>CFBundleIdentifier</key><string>app.tinydictation</string>
  <key>CFBundleExecutable</key><string>tiny-dictation</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Чтобы превращать вашу речь в текст. Звук не покидает этот компьютер.</string>
</dict></plist>
PLIST
# signed for this Mac only: macOS asks for the permissions again after each build
codesign --force --sign - "$app"
echo "Готово: $app"
