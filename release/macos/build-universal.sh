#!/usr/bin/env bash
# Both preview jobs start with the same ad-hoc bundle. Distribution signing runs later.
set -euo pipefail
cd "$(dirname "$0")/../.."
unset WINC_UPDATE_CHANNELS WINC_UPDATE_PUBLIC_KEY WINC_REMOTE_SERVERS
rustup target add x86_64-apple-darwin
for target in aarch64-apple-darwin x86_64-apple-darwin; do
  cargo build --release --locked --target "$target" -p winc -p winc-pty
done

cargo xtask app --target aarch64-apple-darwin --no-build
bundle="$PWD/target/universal/release/bundle/macos"
app="$bundle/winc.app"
mkdir -p "$bundle"
[[ ! -e "$app" ]] || { echo "stale app at $app" >&2; exit 1; }
mv target/aarch64-apple-darwin/release/bundle/winc.app "$app"
for name in winc winc-pty; do
  lipo -create "target/aarch64-apple-darwin/release/$name" \
    "target/x86_64-apple-darwin/release/$name" -output "$app/Contents/MacOS/$name"
  chmod 755 "$app/Contents/MacOS/$name"
done

# Re-seal both merged binaries, leaving Sparkle's own signature intact.
codesign --force --sign - "$app/Contents/MacOS/winc-pty"
codesign --force --sign - "$app"
codesign --verify --deep --strict "$app"
