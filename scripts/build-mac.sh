#!/bin/bash
# Builds dist/TinyDictation.dmg for Apple Silicon and Intel. Needs Xcode Command Line Tools and Rust.
set -euo pipefail
cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET=11.0
targets=(aarch64-apple-darwin x86_64-apple-darwin)
rustup target add "${targets[@]}"
for target in "${targets[@]}"; do
  cargo build --release --locked --target "$target"
done

app="dist/app/Tiny Dictation.app"
rm -rf dist/app dist/TinyDictation.dmg
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/tiny-dictation" target/{aarch64,x86_64}-apple-darwin/release/tiny-dictation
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
plutil -lint "$app/Contents/Info.plist"
# not signed with an Apple developer certificate: macOS asks to confirm the first start
codesign --force --sign - "$app"
codesign --verify --strict "$app"
ln -s /Applications dist/app/Applications
# on GitHub's Macs this fails now and then with "Resource busy"
for try in 1 2 3 4 5; do
  hdiutil create -volname "Tiny Dictation" -srcfolder dist/app -format UDZO -ov dist/TinyDictation.dmg && break
  [ "$try" = 5 ] && exit 1
  sleep 10
done
echo "Готово: dist/TinyDictation.dmg"
