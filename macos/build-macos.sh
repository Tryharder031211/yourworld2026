#!/usr/bin/env bash
# Build bản Lừa Chill cho macOS (Apple Silicon arm64 + Intel x64: .dmg & .zip)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESKTOP_DIR="$SCRIPT_DIR/../desktop"

cd "$DESKTOP_DIR"
npm install
CSC_IDENTITY_AUTO_DISCOVERY=false npm run build:mac

echo "macOS builds ready in: $DESKTOP_DIR/dist"
ls -lh "$DESKTOP_DIR/dist"/*.dmg "$DESKTOP_DIR/dist"/*.zip 2>/dev/null || true
