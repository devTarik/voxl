#!/usr/bin/env bash
set -euo pipefail

REPO="devTarik/voxl"
UDEV_RULE_PATH="/etc/udev/rules.d/99-voxl-uinput.rules"
UDEV_RULE='KERNEL=="uinput", GROUP="input", MODE="0660", OPTIONS+="static_node=uinput"'

log() { printf '\033[1;34m[VoxL]\033[0m %s\n' "$*"; }
warn() { printf '\033[1;33m[VoxL]\033[0m %s\n' "$*"; }
err() { printf '\033[1;31m[VoxL]\033[0m %s\n' "$*" >&2; exit 1; }

require_cmd() {
  command -v "$1" >/dev/null 2>&1 || err "Missing required command: $1"
}

require_cmd curl
require_cmd python3

ARCH="$(uname -m)"
case "$ARCH" in
  x86_64)  ARCH_DEB="amd64"; ARCH_RPM="x86_64"; ARCH_APP="amd64" ;;
  aarch64) ARCH_DEB="arm64"; ARCH_RPM="aarch64"; ARCH_APP="aarch64" ;;
  *) err "Unsupported CPU architecture: $ARCH" ;;
esac

detect_pkg_mgr() {
  if command -v apt-get >/dev/null 2>&1; then
    echo "apt"
  elif command -v dnf >/dev/null 2>&1; then
    echo "dnf"
  elif command -v pacman >/dev/null 2>&1; then
    echo "pacman"
  else
    echo "appimage"
  fi
}

PKG_MGR="$(detect_pkg_mgr)"
log "Detected package manager: $PKG_MGR ($ARCH)"

log "Fetching latest release info from GitHub ($REPO)..."
RELEASE_JSON="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest")" || \
  err "Could not fetch the latest release from GitHub."

find_asset_url() {
  local pattern="$1"
  RELEASE_JSON="$RELEASE_JSON" PATTERN="$pattern" python3 - <<'PY'
import json, os, re
data = json.loads(os.environ["RELEASE_JSON"])
pattern = os.environ["PATTERN"]
for asset in data.get("assets", []):
    name = asset.get("name", "")
    if re.search(pattern, name, re.IGNORECASE):
        print(asset.get("browser_download_url", ""))
        break
PY
}

TMPDIR="$(mktemp -d)"
trap 'rm -rf "$TMPDIR"' EXIT

install_package() {
  local url=""
  local file=""

  case "$PKG_MGR" in
    apt)
      url="$(find_asset_url "_${ARCH_DEB}\.deb$")"
      if [ -n "$url" ]; then
        file="$TMPDIR/voxl.deb"
        log "Downloading $url"
        curl -fL "$url" -o "$file"
        sudo apt-get update -qq
        sudo apt-get install -y "$file"
        return 0
      fi
      ;;
    dnf)
      url="$(find_asset_url "\.${ARCH_RPM}\.rpm$")"
      if [ -n "$url" ]; then
        file="$TMPDIR/voxl.rpm"
        log "Downloading $url"
        curl -fL "$url" -o "$file"
        sudo dnf install -y "$file"
        return 0
      fi
      ;;
    pacman)
      # Arch falls through to AppImage below.
      ;;
  esac

  url="$(find_asset_url "_${ARCH_APP}\.AppImage$")"
  [ -n "$url" ] || err "No compatible release package found for $PKG_MGR / $ARCH."

  local install_dir="${HOME}/.local/bin"
  mkdir -p "$install_dir"
  file="${install_dir}/voxl"
  log "Downloading AppImage: $url"
  curl -fL "$url" -o "$file"
  chmod +x "$file"
  log "Installed VoxL AppImage to $file"
}

configure_uinput() {
  log "Configuring /dev/uinput permissions for virtual paste..."
  if [ ! -f "$UDEV_RULE_PATH" ] || ! grep -q 'KERNEL=="uinput"' "$UDEV_RULE_PATH"; then
    echo "$UDEV_RULE" | sudo tee "$UDEV_RULE_PATH" >/dev/null
    sudo udevadm control --reload-rules
    sudo udevadm trigger /dev/uinput 2>/dev/null || true
  fi

  local need_relogin=0
  if ! id -nG "$USER" | tr ' ' '\n' | grep -qx "input"; then
    sudo usermod -aG input "$USER"
    need_relogin=1
  fi

  if [ "$need_relogin" -eq 1 ]; then
    warn "Added '$USER' to the 'input' group. Log out and back in for paste permissions to take effect."
  fi
}

install_package
configure_uinput

cat <<'EOF'

VoxL installed successfully!

Next steps:
  1. Launch VoxL from your app menu (or run `voxl`).
  2. Open the VoxL tray icon -> Settings.
  3. Download a local tinyasr language pack (e.g. en, ru, uk) — no API key needed!
     (Or switch to Groq API if you prefer cloud transcription.)
  4. Bind a global keyboard shortcut in your desktop settings to:

       voxl --toggle

EOF
