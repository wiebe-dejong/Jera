#!/bin/sh
# Bouwt Jera.app, met het icoon, en zet hem in /Applications, of in de map die ik noem.
# Gebruik: app/bundel.sh [map]
set -e
map="$(cd "${1:-/Applications}" && pwd)"
cd "$(dirname "$0")"
~/.cargo/bin/cargo build --release

app="$map/Jera.app"
versie="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
iconset="$(mktemp -d)/Jera.iconset"
mkdir -p "$iconset"
# Een vol vierkant: macOS geeft het zelf de hoeken en de rand. Een png in RGB: een met een kleurenpalet komt in een grijs kader. Met eigen hoeken komt het in een grijs kader.
for m in 16 32 128 256 512; do
  sips -z $m $m iconen/dock-vol.png --out "$iconset/icon_${m}x${m}.png" >/dev/null
  sips -z $((m * 2)) $((m * 2)) iconen/dock-vol.png --out "$iconset/icon_${m}x${m}@2x.png" >/dev/null
done

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/jera "$app/Contents/MacOS/Jera"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Jera.icns"
cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Jera</string>
  <key>CFBundleDisplayName</key><string>Jera</string>
  <key>CFBundleExecutable</key><string>Jera</string>
  <key>CFBundleIdentifier</key><string>local.jera</string>
  <key>CFBundleIconFile</key><string>Jera</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$versie</string>
  <key>NSHighResolutionCapable</key><true/>
  <!-- Zonder deze tekst weigert macOS de microfoon aan elk programma in de terminal, zonder het te vragen. -->
  <key>NSMicrophoneUsageDescription</key><string>Een programma in de terminal wil de microfoon gebruiken.</string>
</dict>
</plist>
EOF
# Een vast certificaat (Jera, in de sleutelhanger): dan houdt macOS de toestemmingen vast over updates heen.
codesign --force --sign Jera "$app"
# Alleen de Jera in /Applications is de app die macOS moet kennen.
[ "$map" != /Applications ] ||
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$app"
echo "$app"
