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
codesign --force --sign - "$bundle"
codesign --verify --strict --verbose=2 "$bundle"
file "$bundle/Contents/MacOS/Nox"
find "$bundle" -type f -exec stat -f '%z' {} + | awk '{n+=$1}END{print "Bundle logical bytes:",n}'
ditto -c -k --keepParent "$bundle" "$out/Nox.zip"
echo "Local test app: $bundle"
