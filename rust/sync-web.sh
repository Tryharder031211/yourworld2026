#!/usr/bin/env bash
# Đồng bộ mã nguồn web Lừa Chill vào rust/www trước khi đóng gói release (macOS / Linux)
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WEB_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
OUT_DIR="$SCRIPT_DIR/www"

rm -rf "$OUT_DIR"
mkdir -p "$OUT_DIR"

for f in index.html config.js pwa.webmanifest sw.js; do
  [ -f "$WEB_ROOT/$f" ] && cp "$WEB_ROOT/$f" "$OUT_DIR/$f"
done

for d in assets core module-suc-khoe module-tycoon-tamly; do
  [ -d "$WEB_ROOT/$d" ] && cp -R "$WEB_ROOT/$d" "$OUT_DIR/$d"
done

echo "Synced Lừa Chill web assets into $OUT_DIR"
