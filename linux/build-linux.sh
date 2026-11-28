#!/usr/bin/env bash
# Build bản Lừa Chill cho Linux (.AppImage, .deb, .tar.gz)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESKTOP_DIR="$SCRIPT_DIR/../desktop"

cd "$DESKTOP_DIR"
npm install
CSC_IDENTITY_AUTO_DISCOVERY=false npm run build:linux

echo "Linux builds ready in: $DESKTOP_DIR/dist"
ls -lh "$DESKTOP_DIR/dist"/*.AppImage "$DESKTOP_DIR/dist"/*.deb "$DESKTOP_DIR/dist"/*.tar.gz 2>/dev/null || true
