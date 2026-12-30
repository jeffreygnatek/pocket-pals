#!/bin/sh
set -eu
cd "$(dirname "$0")"
dest="${1:-dist}"
mkdir -p "$dest"
cargo build --locked --release
bin="${CARGO_TARGET_DIR:-target}/release/pocket-pals"
arch=$(uname -m)
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
folder="$stage/pocket-pals"
mkdir -p "$folder/pets"
install -m755 "$bin" "$folder/pocket-pals"
cp pets/*.json "$folder/pets/"
cp README.md "$folder/"
tar -C "$stage" -czf "$dest/Pocket-Pals-linux-$arch.tar.gz" pocket-pals
if command -v dpkg-deb >/dev/null && command -v dpkg >/dev/null; then
    deb="$stage/deb"
    debarch=$(dpkg --print-architecture)
    version=$(awk -F'"' '/^version *=/{print $2;exit}' Cargo.toml)
    mkdir -p "$deb/DEBIAN" "$deb/usr/bin" "$deb/usr/share/pocket-pals/pets" \
        "$deb/usr/share/applications" "$deb/usr/share/icons/hicolor/256x256/apps"
    install -m755 "$bin" "$deb/usr/bin/pocket-pals"
    cp pets/*.json "$deb/usr/share/pocket-pals/pets/"
    "$bin" --icon "$deb/usr/share/icons/hicolor/256x256/apps/pocket-pals.png" 256
    cat > "$deb/usr/share/applications/pocket-pals.desktop" <<'DESKTOP'
[Desktop Entry]
Type=Application
Name=Pocket Pals
Comment=A small animated desktop companion
Exec=pocket-pals
Icon=pocket-pals
Terminal=false
Categories=Utility;
DESKTOP
    cat > "$deb/DEBIAN/control" <<CONTROL
Package: pocket-pals
Version: $version
Architecture: $debarch
Maintainer: Pocket Pals local build <local@localhost>
Depends: libc6 (>= 2.34), libgcc-s1, libgtk-3-0 (>= 3.22) | libgtk-3-0t64, libcairo2, libglib2.0-0 | libglib2.0-0t64
Recommends: libgtk-layer-shell0, libvulkan1
Description: Small animated desktop pets for X11 and Wayland
 Choose a character, drag it across your desktop, or put it to sleep.
CONTROL
    dpkg-deb --root-owner-group --build "$deb" "$dest/pocket-pals_${version}_${debarch}.deb"
fi
