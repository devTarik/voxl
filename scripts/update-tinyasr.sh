#!/usr/bin/env bash
set -euo pipefail

# Updates src-tauri/vendor/tinyasr from upstream dkaraush/tinyasr without downloading
# the full 2 GB git history, using shallow blobless sparse checkout (~350 KiB).

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DEST="$REPO_ROOT/src-tauri/vendor/tinyasr"
TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

echo "[VoxL] Fetching latest tinyasr source..."
git clone --depth 1 --filter=blob:none --no-checkout \
  https://github.com/dkaraush/tinyasr.git "$TMP_DIR"
git -C "$TMP_DIR" sparse-checkout init --cone
git -C "$TMP_DIR" sparse-checkout set src
git -C "$TMP_DIR" checkout

COMMIT="$(git -C "$TMP_DIR" rev-parse HEAD)"

rm -rf "$DEST"
mkdir -p "$DEST"
cp -r "$TMP_DIR/Cargo.toml" "$TMP_DIR/LICENSE" "$TMP_DIR/src" "$DEST/"

echo "[VoxL] Updated src-tauri/vendor/tinyasr to commit $COMMIT"
echo "[VoxL] Run: cd src-tauri && cargo test"
