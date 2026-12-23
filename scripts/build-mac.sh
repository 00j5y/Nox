#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)" != Darwin ]]; then
    echo "Requires macOS with the Apple SDK." >&2
    exit 1
fi
export MACOSX_DEPLOYMENT_TARGET=14.0
export CARGO_TARGET_DIR="$PWD/target"
xcrun --show-sdk-path
plutil -lint packaging/Info.plist
cargo build --release --locked --bin nox
mkdir -p dist
out="$(mktemp -d "$PWD/dist/local.XXXXXXXX")"
bundle="$out/Nox.app"
mkdir -p "$bundle/Contents/MacOS"
install -m 755 target/release/nox "$bundle/Contents/MacOS/Nox"
install -m 644 packaging/Info.plist "$bundle/Contents/Info.plist"
icons="$out/Nox.iconset"
mkdir -p "$icons" "$bundle/Contents/Resources"
for size in 16 32 128 256 512; do
    sips -z "$size" "$size" packaging/Nox.png --out "$icons/icon_${size}x${size}.png" >/dev/null
    double=$((size*2))
    sips -z "$double" "$double" packaging/Nox.png --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$bundle/Contents/Resources/Nox.icns"
codesign --force --sign - "$bundle"
codesign --verify --strict --verbose=2 "$bundle"
file "$bundle/Contents/MacOS/Nox"
find "$bundle" -type f -exec stat -f '%z' {} + | awk '{n+=$1}END{print "Bundle logical bytes:",n}'
ditto -c -k --keepParent "$bundle" "$out/Nox.zip"
mkdir "$out/image"
ditto "$bundle" "$out/image/Nox.app"
ln -s /Applications "$out/image/Applications"
hdiutil create -volname "Nox Local" -srcfolder "$out/image" -format UDZO "$out/Nox.dmg"
hdiutil verify "$out/Nox.dmg"
echo "Local test app: $bundle"
