#!/bin/sh
# Bouwt Jera.app, met het icoon, en zet hem in /Applications, of in de map die ik noem.
# Gebruik: app/bundel.sh [map]
#
# JERA_ONDERTEKEN=<identiteit>  ondertekent daarmee, `-` is ad hoc. Zonder: het certificaat Jera uit
#                               de sleutelhanger, en als dat er niet is ad hoc.
# JERA_NOTARIS=<profiel>        laat Apple de app nakijken, met dit profiel van `notarytool
#                               store-credentials`. Vraagt een Developer ID in JERA_ONDERTEKEN.
# JERA_BIN=<build>              neemt die build in plaats van er een te maken.
set -e
map="$(cd "${1:-/Applications}" && pwd)"
[ -z "$JERA_BIN" ] || JERA_BIN="$(cd "$(dirname "$JERA_BIN")" && pwd)/$(basename "$JERA_BIN")"
cd "$(dirname "$0")"

stop() { echo "$1" >&2; exit 1; }
wie="$JERA_ONDERTEKEN"
if [ -z "$wie" ]; then
  # Een vast certificaat: dan houdt macOS de toestemmingen vast over updates heen.
  wie=-
  ! security find-identity -p codesigning | grep -q '"Jera"' || wie=Jera
fi
case "${JERA_NOTARIS:+aan} $wie" in
  "aan Developer ID Application"*) ;;
  aan*) stop "Apple kijkt alleen een app na met een Developer ID: zet JERA_ONDERTEKEN." ;;
esac

if [ -z "$JERA_BIN" ]; then
  # Zonder de paden van deze Mac in de binary. Via --config: zo blijven de rustflags uit een
  # config.toml gelden. RUSTFLAGS gaat daar in cargo boven, dus staat die er, dan komt het daarbij.
  kort="--remap-path-prefix=$HOME=~"
  if [ -n "$RUSTFLAGS" ]; then
    RUSTFLAGS="$RUSTFLAGS $kort" ~/.cargo/bin/cargo build --release
  else
    ~/.cargo/bin/cargo build --release --config "build.rustflags=['$kort']"
  fi
fi
versie="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"

# Naast het doel, zodat de app die er staat blijft tot de nieuwe af is.
tmp="$(mktemp -d "$map/.Jera-bundel.XXXXXX")"
trap 'rm -rf "$tmp"' EXIT
app="$tmp/Jera.app"
iconset="$tmp/Jera.iconset"
mkdir -p "$iconset"
# Een vol vierkant: macOS geeft het zelf de hoeken en de rand. Een png in RGB: een met een kleurenpalet komt in een grijs kader. Met eigen hoeken komt het in een grijs kader.
for m in 16 32 128 256 512; do
  sips -z $m $m iconen/dock-vol.png --out "$iconset/icon_${m}x${m}.png" >/dev/null
  sips -z $((m * 2)) $((m * 2)) iconen/dock-vol.png --out "$iconset/icon_${m}x${m}@2x.png" >/dev/null
done

mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/en.lproj" "$app/Contents/Resources/nl.lproj"
cp "${JERA_BIN:-target/release/jera}" "$app/Contents/MacOS/Jera"
# Waar de losse onderdelen van de build stonden, hoort er niet in; de namen van functies blijven, voor
# een crashverslag.
strip -S "$app/Contents/MacOS/Jera" 2>/dev/null
[ -n "$JERA_BIN" ] || ! LC_ALL=C grep -aqF "$HOME/" "$app/Contents/MacOS/Jera" || stop "In de build staan paden uit $HOME."
iconutil -c icns "$iconset" -o "$app/Contents/Resources/Jera.icns"
cp LICENTIES.html "$app/Contents/Resources/"
# LSMinimumSystemVersion: gpui bouwt zijn Metal-shaders voor macOS 12 (build.rs van gpui-pre-apple).
cat > "$app/Contents/Info.plist" <<EINDE
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Jera</string>
  <key>CFBundleDisplayName</key><string>Jera</string>
  <key>CFBundleExecutable</key><string>Jera</string>
  <!-- Blijft zo: aan dit id en het certificaat hangen de toestemmingen die macOS onthoudt. -->
  <key>CFBundleIdentifier</key><string>local.jera</string>
  <key>CFBundleIconFile</key><string>Jera</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$versie</string>
  <key>CFBundleVersion</key><string>$versie</string>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>LSMinimumSystemVersion</key><string>12.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
  <key>NSHumanReadableCopyright</key><string>$(sed -n 's/^Copyright (c)/©/p' ../LICENSE)</string>
  <key>NSHighResolutionCapable</key><true/>
  <!-- Zonder deze teksten weigert macOS het aan elk programma in de terminal, zonder het te vragen.
       De vertalingen staan in en.lproj en nl.lproj. -->
  <key>NSMicrophoneUsageDescription</key><string>A program in the terminal wants to use the microphone.</string>
  <key>NSAppleEventsUsageDescription</key><string>A program in the terminal wants to control another app.</string>
</dict>
</plist>
EINDE
cat > "$app/Contents/Resources/en.lproj/InfoPlist.strings" <<'EINDE'
"NSMicrophoneUsageDescription" = "A program in the terminal wants to use the microphone.";
"NSAppleEventsUsageDescription" = "A program in the terminal wants to control another app.";
EINDE
cat > "$app/Contents/Resources/nl.lproj/InfoPlist.strings" <<'EINDE'
"NSMicrophoneUsageDescription" = "Een programma in de terminal wil de microfoon gebruiken.";
"NSAppleEventsUsageDescription" = "Een programma in de terminal wil een andere app besturen.";
EINDE
plutil -lint -s "$app/Contents/Info.plist" "$app/Contents/Resources/"*.lproj/InfoPlist.strings

if [ -n "$JERA_NOTARIS" ]; then
  # Met de hardened runtime mag een programma in de terminal alleen wat hier staat.
  cat > "$tmp/rechten.plist" <<'EINDE'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>com.apple.security.device.audio-input</key><true/>
  <key>com.apple.security.automation.apple-events</key><true/>
</dict>
</plist>
EINDE
  codesign --force --options runtime --timestamp --entitlements "$tmp/rechten.plist" --sign "$wie" "$app"
  ditto -c -k --keepParent "$app" "$tmp/Jera.zip"
  # `notarytool` stopt ook netjes als Apple de app afkeurt, dus de staat telt.
  xcrun notarytool submit "$tmp/Jera.zip" --keychain-profile "$JERA_NOTARIS" --wait | tee "$tmp/notaris.txt" >&2
  grep -q 'status: Accepted' "$tmp/notaris.txt" || stop "Apple keurde de app niet goed."
  xcrun stapler staple -q "$app"
else
  codesign --force --sign "$wie" "$app"
fi
codesign --verify --deep --strict "$app"

rm -rf "$map/Jera.app"
mv "$app" "$map/Jera.app"
# Alleen de Jera in /Applications is de app die macOS moet kennen.
[ "$map" != /Applications ] ||
  /System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister -f "$map/Jera.app"
echo "$map/Jera.app"
