#!/bin/bash
set -eu
cd "$(dirname "$0")"
export MACOSX_DEPLOYMENT_TARGET=13.0
cargo build --locked --release
bin="${CARGO_TARGET_DIR:-target}/release/pocket-pals"
app="${1:-Pocket Pals.app}"
tmp=$(mktemp -d)
icons="$tmp/Pet.iconset"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources/pets" "$icons"
cp "$bin" "$app/Contents/MacOS/pocket-pals"
cp Info.plist "$app/Contents/"
cp pets/*.json "$app/Contents/Resources/pets/"
for s in 16 32 128 256 512; do
  "$bin" --icon "$icons/icon_${s}x${s}.png" "$s"
  "$bin" --icon "$icons/icon_${s}x${s}@2x.png" "$((s*2))"
done
/usr/bin/perl -e '
  my @codes=qw(icp4 ic11 icp5 ic12 ic07 ic13 ic08 ic14 ic09 ic10);
  local $/;
  my $data="";
  foreach my $file (@ARGV) {
     open my $fh, "<", $file or die $!;
     my $bytes=<$fh>;
     $data.=pack("a4N",shift @codes,8+length($bytes)).$bytes;
  }
  print pack("a4N","icns",8+length($data)).$data;
' "$icons"/icon_{16x16,32x32,128x128,256x256,512x512}{,@2x}.png > "$app/Contents/Resources/Pet.icns"
rm -r "$tmp"
xattr -d com.apple.FinderInfo "$app" 2>/dev/null || true
codesign --force --sign - "$app"
codesign --verify --strict "$app"
