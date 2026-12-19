#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
name=cosmic-smartenergy-monitor
id=com.gpkvt.CosmicSmartEnergyMonitor
version="$(python3 packaging/version.py current)"
arch="$(dpkg --print-architecture)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
root="$work/$name"
install -Dm755 "target/release/$name" "$root/usr/bin/$name"
install -Dm644 "data/$id.desktop" "$root/usr/share/applications/$id.desktop"
install -Dm644 "data/$id.svg" "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
install -Dm644 LICENSE "$root/usr/share/doc/$name/copyright"
mkdir -p "$work/debian" "$root/DEBIAN" dist
cat > "$work/debian/control" <<EOF
Source: $name
Section: utils
Priority: optional
Maintainer: COSMIC SmartEnergy Monitor contributors <noreply@github.com>

Package: $name
Architecture: any
Description: COSMIC panel applet for smart home monitoring
EOF
depends="$(cd "$work" && dpkg-shlibdeps -O -e "$root/usr/bin/$name" | sed -n 's/^shlibs:Depends=//p')"
cat > "$root/DEBIAN/control" <<EOF
Package: $name
Version: $version
Architecture: $arch
Section: utils
Priority: optional
Maintainer: COSMIC SmartEnergy Monitor contributors <noreply@github.com>
Depends: $depends
Homepage: https://gpkvt.github.io/cosmic-ext-smart-monitor-applet/
Description: COSMIC panel applet for smart home monitoring
 Monitor power, energy and environmental readings from supported devices.
EOF
dpkg-deb --root-owner-group --build "$root" "dist/${name}_${version}_${arch}.deb"
