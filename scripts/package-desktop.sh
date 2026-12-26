#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
platform=$1
name=Attentracker-$platform
mkdir -p artifacts "$name"
cp -R LICENSE LICENSES NOTICE KIYOSHIMA.json README.md "$name/"
bin=app/desktop/src-tauri/target/release/attentracker-desktop
case "$platform" in
  windows-*)
    cp "$bin.exe" "$name/Attentracker.exe"
    7z a -tzip "artifacts/$name.zip" "$name" >/dev/null
    ;;
  linux-*)
    install -m755 "$bin" "$name/attentracker"
    if ldd "$name/attentracker" | grep 'not found'; then exit 1; fi
    tar czf "artifacts/$name.tar.gz" "$name"
    arch=amd64
    if [[ $platform == linux-arm64 ]];then arch=arm64;fi
    mkdir -p deb/DEBIAN deb/usr/bin deb/usr/share/{applications,pixmaps}
    cp "$name/attentracker" deb/usr/bin/
    cp app/desktop/src-tauri/icons/icon.png deb/usr/share/pixmaps/attentracker.png
    cp -R "$name" deb/usr/share/attentracker
    unlink deb/usr/share/attentracker/attentracker
    printf '%s\n' '[Desktop Entry]' 'Name=Attentracker' 'Type=Application' 'Exec=attentracker' 'Icon=attentracker' 'Categories=Education;Utility;' > deb/usr/share/applications/attentracker.desktop
    cat > deb/DEBIAN/control <<DEB
Package: attentracker
Version: 0.2.0
Architecture: $arch
Maintainer: Kiyoro <a@kiyo.ro>
Depends: libc6 (>= 2.39), libwebkit2gtk-4.1-0, libgtk-3-0t64, libayatana-appindicator3-1, libasound2t64, libxss1, xdg-utils
Description: Local-first activity estimates for work and study
DEB
    dpkg-deb --root-owner-group --build deb "artifacts/$name.deb"
    ;;
  macos-*)
    app="$name/Attentracker.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources" Attentracker.iconset
    install -m755 "$bin" "$app/Contents/MacOS/Attentracker"
    cp app/desktop/src-tauri/Info.plist "$app/Contents/"
    for size in 16 32 128 256 512;do
      for scale in 1 2;do
        count=$((size*scale))
        suffix=""
        if [ "$scale" = 2 ]; then suffix=@2x;fi
        sips -z "$count" "$count" app/desktop/src-tauri/icons/icon.png --out "Attentracker.iconset/icon_${size}x${size}${suffix}.png" >/dev/null
      done
    done
    iconutil -c icns Attentracker.iconset -o "$app/Contents/Resources/Attentracker.icns"
    plutil -lint "$app/Contents/Info.plist"
    codesign --force --sign - "$app"
    codesign --verify --strict "$app"
    ditto -c -k --keepParent "$name" "artifacts/$name.zip"
    ;;
  *) exit 2 ;;
esac
