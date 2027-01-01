#!/usr/bin/env bash
# Empacota os binários já compilados: packaging/package.sh <versão> <rótulo-da-arquitetura>
set -euo pipefail
cd "$(dirname "$0")/.."
VERSION="$1"
ARCH="$2"
ID=com.duanlee.synapse
ICONS=assets/app-icon
DOCS=(README.md LICENSE-MIT LICENSE-APACHE NOTICE assets/fonts/OFL-Figtree.txt assets/fonts/OFL-JetBrainsMono.txt)
rm -rf dist build-pkg
mkdir -p dist build-pkg

if [[ "$(uname)" == Darwin ]]; then
  APP=build-pkg/dmg/Synapse.app
  mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" build-pkg/icon.iconset
  cp target/release/synapse target/release/synapse-cli "$APP/Contents/MacOS/"
  cp "${DOCS[@]}" "$APP/Contents/Resources/"
  for s in 16 32 128 256 512; do
    sips -z $s $s $ICONS/synapse-1024.png --out build-pkg/icon.iconset/icon_${s}x${s}.png >/dev/null
    sips -z $((s * 2)) $((s * 2)) $ICONS/synapse-1024.png --out build-pkg/icon.iconset/icon_${s}x${s}@2x.png >/dev/null
  done
  iconutil -c icns build-pkg/icon.iconset -o "$APP/Contents/Resources/synapse.icns"
  cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Synapse</string>
  <key>CFBundleIdentifier</key><string>$ID</string>
  <key>CFBundleExecutable</key><string>synapse</string>
  <key>CFBundleIconFile</key><string>synapse</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$VERSION</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
  codesign --force --deep --sign - "$APP" # assinatura local, sem notarização
  ln -s /Applications build-pkg/dmg/Applications
  hdiutil create -volname Synapse -srcfolder build-pkg/dmg -ov -format UDZO "dist/Synapse-$VERSION-macos-$ARCH.dmg"
  exit 0
fi

# Linux: tar.gz, .deb e AppImage
ROOT=build-pkg/root
install -Dm755 -t $ROOT/usr/bin target/release/synapse target/release/synapse-cli
install -Dm644 -t $ROOT/usr/share/doc/synapse "${DOCS[@]}"
mkdir -p $ROOT/usr/share/icons/hicolor $ROOT/usr/share/applications
cp -r $ICONS/hicolor/*x*/ $ICONS/hicolor/scalable $ROOT/usr/share/icons/hicolor/
find $ROOT/usr/share/icons -name '*.attribution' -delete
cat > $ROOT/usr/share/applications/$ID.desktop <<DESKTOP
[Desktop Entry]
Type=Application
Name=Synapse
Comment=Download and convert media
Exec=synapse
Icon=$ID
TryExec=synapse
Terminal=false
Categories=AudioVideo;
DESKTOP

tar -C $ROOT/usr -czf "dist/synapse-$VERSION-linux-$ARCH.tar.gz" .

cp -r $ROOT build-pkg/deb
mkdir build-pkg/deb/DEBIAN
cat > build-pkg/deb/DEBIAN/control <<CONTROL
Package: synapse-media
Version: ${VERSION//-/\~}
Architecture: amd64
Maintainer: Duan Lee <DuanLeeDom@users.noreply.github.com>
Depends: libc6, libgcc-s1
Recommends: ffmpeg, yt-dlp, imagemagick
Description: Download, convert and standardize media
CONTROL
dpkg-deb --root-owner-group --build build-pkg/deb "dist/synapse-$VERSION-linux-amd64.deb"

if [[ -n "${APPIMAGETOOL:-}" ]]; then
  cp -r $ROOT build-pkg/AppDir
  cp $ROOT/usr/share/applications/$ID.desktop build-pkg/AppDir/
  cp $ICONS/hicolor/512x512/apps/$ID.png build-pkg/AppDir/
  cp $ICONS/hicolor/512x512/apps/$ID.png build-pkg/AppDir/.DirIcon
  ln -s usr/bin/synapse build-pkg/AppDir/AppRun
  ARCH=x86_64 "$APPIMAGETOOL" --appimage-extract-and-run build-pkg/AppDir "dist/Synapse-$VERSION-linux-$ARCH.AppImage"
fi
