#!/bin/sh
# ZipS.app バンドルを組み立てる
set -e
cd "$(dirname "$0")/.."

cargo build --release

APP=dist/ZipS.app
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

cp target/release/zips "$APP/Contents/MacOS/ZipS"
cp assets/AppIcon.icns "$APP/Contents/Resources/AppIcon.icns"

cat > "$APP/Contents/Info.plist" <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleName</key>
	<string>ZipS</string>
	<key>CFBundleDisplayName</key>
	<string>ZipS</string>
	<key>CFBundleIdentifier</key>
	<string>local.zips.gui</string>
	<key>CFBundleExecutable</key>
	<string>ZipS</string>
	<key>CFBundleIconFile</key>
	<string>AppIcon</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>0.1.0</string>
	<key>CFBundleVersion</key>
	<string>1</string>
	<key>LSMinimumSystemVersion</key>
	<string>11.0</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSPrincipalClass</key>
	<string>NSApplication</string>
</dict>
</plist>
EOF

# ad-hoc署名 (ローカル実行用)
codesign --force -s - "$APP"

echo "完了: $APP"
