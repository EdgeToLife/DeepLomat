#!/bin/sh
# Собирает установщик: package.sh путь/к/DeepLomat.app куда.pkg
set -eu
here=$(cd "$(dirname "$0")" && pwd)
app=$1
out=$2
version=$(/usr/libexec/PlistBuddy -c "Print CFBundleShortVersionString" "$app/Contents/Info.plist")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

mkdir "$work/root"
ditto "$app" "$work/root/DeepLomat.app"
# Иначе macOS обновит копию, которую найдёт где-нибудь в «Загрузках», а не ту, что в «Программах».
pkgbuild --analyze --root "$work/root" "$work/app.plist"
plutil -replace 0.BundleIsRelocatable -bool false "$work/app.plist"
pkgbuild --root "$work/root" --component-plist "$work/app.plist" --scripts "$here/scripts" \
  --identifier io.github.edgetolife.deeplomat --version "$version" \
  --install-location /Applications "$work/app.pkg"
productbuild --distribution "$here/distribution.xml" --package-path "$work" "$out"
