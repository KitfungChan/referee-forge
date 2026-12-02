#!/usr/bin/env bash
# Build dist/Referee_Forge-<version>-x86_64.AppImage from a release build.
# Build on the oldest distro you want to support (CI uses Ubuntu 22.04):
# the AppImage runs on systems with the same or a newer glibc.
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION="${VERSION:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)}"
ARCH=x86_64
APPDIR=target/AppDir
OUT="dist/Referee_Forge-${VERSION}-${ARCH}.AppImage"

cargo build --release -p rf-app -p rf-cli

rm -rf "$APPDIR"
mkdir -p "$APPDIR/usr/bin" "$APPDIR/usr/lib" "$APPDIR/usr/share/applications" \
         "$APPDIR/usr/share/icons/hicolor/512x512/apps"
install -m755 target/release/referee-forge target/release/referee-forge-cli "$APPDIR/usr/bin/"
install -m755 packaging/AppRun "$APPDIR/AppRun"
install -m644 packaging/referee-forge.desktop "$APPDIR/referee-forge.desktop"
install -m644 packaging/referee-forge.desktop "$APPDIR/usr/share/applications/"
install -m644 packaging/referee-forge.png "$APPDIR/referee-forge.png"
install -m644 packaging/referee-forge.png "$APPDIR/usr/share/icons/hicolor/512x512/apps/"
ln -sf referee-forge.png "$APPDIR/.DirIcon"

# Bundle the keyboard libraries the window links to; graphics (Vulkan,
# Wayland, X11) and glibc come from the host system.
for lib in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    path="$(ldconfig -p | awk -v l="$lib" '$1 == l && /x86-64/ {print $NF; exit}')"
    if [ -n "$path" ]; then
        cp -L "$path" "$APPDIR/usr/lib/"
    else
        echo "warning: $lib not found, not bundled" >&2
    fi
done

TOOL="${APPIMAGETOOL:-}"
if [ -z "$TOOL" ]; then
    TOOL=target/appimagetool-${ARCH}.AppImage
    if [ ! -x "$TOOL" ]; then
        curl -fsSL -o "$TOOL" \
          "https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-${ARCH}.AppImage"
        chmod +x "$TOOL"
    fi
fi
mkdir -p dist
# No FUSE on CI runners: let appimagetool unpack itself.
APPIMAGE_EXTRACT_AND_RUN=1 ARCH=$ARCH "$TOOL" "$APPDIR" "$OUT"
echo "built $OUT"
