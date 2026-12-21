#!/usr/bin/env bash
set -euo pipefail

# Packages Rustcalidraw into a signed macOS .app bundle (.app.zip) and .dmg.
# Usage:
#   MACOS_UNIVERSAL=false RUN_TESTS=true RELEASE_VERSION=0.1.0 bash scripts/package-macos.sh

MACOS_UNIVERSAL="${MACOS_UNIVERSAL:-false}"
RUN_TESTS="${RUN_TESTS:-true}"
RAW_VER="${RELEASE_VERSION:-0.1.0}"
SHORT_VERSION="${RAW_VER#v}"
APP_NAME="Rustcalidraw"
APP_BUNDLE="dist/${APP_NAME}.app"

export PATH="${HOME}/.cargo/bin:${PATH}"

if ! command -v rustup >/dev/null 2>&1; then
  echo "Installing rustup (stable, minimal profile)..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
    | sh -s -- -y --default-toolchain stable --profile minimal
  export PATH="${HOME}/.cargo/bin:${PATH}"
else
  rustup toolchain install stable --profile minimal
  rustup default stable
fi

rustup target add aarch64-apple-darwin
if [ "${MACOS_UNIVERSAL}" = "true" ]; then
  rustup target add x86_64-apple-darwin
fi

rustc --version
cargo --version

if [ "${RUN_TESTS}" = "true" ]; then
  cargo test --locked
fi

cargo build --release --locked --target aarch64-apple-darwin

mkdir -p "${APP_BUNDLE}/Contents/MacOS" "${APP_BUNDLE}/Contents/Resources"

if [ "${MACOS_UNIVERSAL}" = "true" ]; then
  cargo build --release --locked --target x86_64-apple-darwin
  lipo -create \
    target/aarch64-apple-darwin/release/rustcalidraw \
    target/x86_64-apple-darwin/release/rustcalidraw \
    -output "${APP_BUNDLE}/Contents/MacOS/rustcalidraw"
  ARCH_LABEL="universal"
else
  cp target/aarch64-apple-darwin/release/rustcalidraw "${APP_BUNDLE}/Contents/MacOS/rustcalidraw"
  ARCH_LABEL="arm64"
fi
chmod +x "${APP_BUNDLE}/Contents/MacOS/rustcalidraw"

cat > "${APP_BUNDLE}/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>en</string>
  <key>CFBundleExecutable</key>
  <string>rustcalidraw</string>
  <key>CFBundleIdentifier</key>
  <string>com.shantanuojha.rustcalidraw</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Rustcalidraw</string>
  <key>CFBundleDisplayName</key>
  <string>Rustcalidraw</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${SHORT_VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${SHORT_VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSPrincipalClass</key>
  <string>NSApplication</string>
  <key>NSHumanReadableCopyright</key>
  <string>Copyright © 2026 Shantanu Ojha. All rights reserved.</string>
</dict>
</plist>
EOF

# Ad-hoc sign so Apple Silicon macOS allows executing the bundle
codesign --force --deep --sign - "${APP_BUNDLE}"

# Package .app.zip preserving macOS bundle metadata
ditto -c -k --sequesterRsrc --keepParent \
  "${APP_BUNDLE}" \
  "dist/Rustcalidraw-macos-${ARCH_LABEL}.app.zip"

# Package .dmg with /Applications drag-to-install link
DMG_STAGE="dist/dmg-stage"
mkdir -p "${DMG_STAGE}"
cp -R "${APP_BUNDLE}" "${DMG_STAGE}/"
ln -s /Applications "${DMG_STAGE}/Applications"

hdiutil create \
  -volname "${APP_NAME}" \
  -srcfolder "${DMG_STAGE}" \
  -ov -format UDZO \
  "dist/Rustcalidraw-macos-${ARCH_LABEL}.dmg"

rm -rf "${DMG_STAGE}" "${APP_BUNDLE}"

(cd dist && shasum -a 256 Rustcalidraw-macos-* > SHA256SUMS-macos.txt)
cat dist/SHA256SUMS-macos.txt
ls -lh dist/
