#!/bin/bash
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Felix Klein (dela-media) and contributors
# Builds the app on this Mac and starts it. A double click is enough, Xcode is not needed.
# Other platforms: docs/BUILDING.md
cd "$(dirname "$0")" || exit 1
exec > >(tee build.log) 2>&1
echo "Building dela OpenSet View – $(date '+%Y-%m-%d %H:%M')"
sw_vers -productVersion; uname -m
finish() { echo; echo "$1"; echo; read -r -p "Press Enter to close this window."; exit "$2"; }

[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
xcode-select -p >/dev/null 2>&1 || finish "ERROR: Command Line Tools are missing. In the Terminal: xcode-select --install" 1
command -v cargo >/dev/null || finish "ERROR: Rust is missing. Install it from https://rustup.rs" 1
rustc --version
MINOR=$(rustc --version | sed -E 's/^rustc 1\.([0-9]+).*/\1/')
if [ "$MINOR" -lt 97 ]; then
  command -v rustup >/dev/null || finish "ERROR: Rust is too old (1.97 or newer needed)." 1
  read -r -p "Rust is too old (1.97 or newer needed). Update now? [y/n] " A
  [ "$A" = "y" ] || finish "Cancelled." 1
  rustup update stable || finish "ERROR: The update failed." 1
fi

export MACOSX_DEPLOYMENT_TARGET=12.0
# Build and sign on the local disk: on a network share both are slow and unreliable.
LOCAL="$HOME/Library/Caches/dela-openset-view-build"
mkdir -p "$LOCAL" || finish "ERROR: Cannot create the local build folder." 1
export CARGO_TARGET_DIR="$LOCAL/target"
cargo build --release --locked -p dela-openset-view --bin dela-openset-view --features custom-protocol || finish "ERROR: The build failed. Details are in build.log." 1

NAME="dela OpenSet View.app"; APP="$LOCAL/$NAME"
rm -rf "$APP" && mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" || finish "ERROR: Cannot create the app folder." 1
cp "$CARGO_TARGET_DIR/release/dela-openset-view" "$APP/Contents/MacOS/dela-openset-view"
# Info.plist: values from app/Info.plist, plus name, identifier and the version from Cargo.toml.
PLIST="$APP/Contents/Info.plist"; cp app/Info.plist "$PLIST"; chmod 644 "$PLIST"
VERSION=$(sed -n '/\[workspace.package\]/,/^$/s/^version = "\(.*\)"/\1/p' Cargo.toml)
[ -n "$VERSION" ] || finish "ERROR: No version number found in Cargo.toml." 1
put() { /usr/bin/plutil -replace "$1" "$2" "$3" "$PLIST" || finish "ERROR: Info.plist: $1" 1; }
put CFBundleName -string "dela OpenSet View"
put CFBundleDisplayName -string "dela OpenSet View"
put CFBundleIdentifier -string com.dela-media.monitor
put CFBundleExecutable -string dela-openset-view
put CFBundleIconFile -string icon
put CFBundlePackageType -string APPL
put CFBundleShortVersionString -string "$VERSION"
put CFBundleVersion -string "$VERSION"
put LSMinimumSystemVersion -string 12.0
put LSApplicationCategoryType -string public.app-category.video
put NSHighResolutionCapable -bool true
cp app/icons/icon.icns "$APP/Contents/Resources/icon.icns"
codesign --force --deep -s - "$APP" || finish "ERROR: Signing failed." 1
codesign --verify --deep --strict "$APP" || finish "ERROR: The signature is not valid." 1

# Put a copy into the project folder; the checked local one is started.
rm -rf "$NAME"; ditto --norsrc --noextattr "$APP" "$NAME" || echo "NOTE: The copy in the project folder is incomplete."
codesign --verify --deep --strict "$NAME" 2>/dev/null && echo "Copy in the project folder checked." || echo "NOTE: The copy in the project folder fails the signature check. The local one is fine."
echo "OK: $APP"
# Two copies running at the same time would fight for the same cameras.
while pgrep -x dela-openset-view >/dev/null; do
  read -r -p "The app is still running. Stop any recording, quit the app, then press Enter. "
done
open "$APP"
finish "Done. The app starts now. You can drag it from the project folder into "Applications"." 0
