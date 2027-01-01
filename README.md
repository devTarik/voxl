# VoxL 🎙️✨

[![Tauri](https://img.shields.io/badge/Tauri-v2-FFC131?logo=tauri&logoColor=white)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-v19-%2361DAFB?logo=react&logoColor=white)](https://react.dev/)
[![tinyasr](https://img.shields.io/badge/Local%20ASR-tinyasr%20(Apache--2.0)-4ade80)](https://github.com/dkaraush/tinyasr)
[![Groq](https://img.shields.io/badge/Optional-Groq%20Whisper--large--v3-orange?logo=openai&logoColor=white)](https://groq.com/)
[![OS](https://img.shields.io/badge/OS-Linux%20(Wayland%20%26%20X11)-E34F26?logo=linux&logoColor=white)](https://kernel.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](https://opensource.org/licenses/MIT)

**VoxL** is a lightweight, offline-first voice typing (dictation) assistant for Linux desktop environments (**Wayland** and **X11**).

By default, it runs **100% locally** with embedded [`tinyasr`](https://github.com/dkaraush/tinyasr) quantized INT4 Zipformer models (~30–38 MiB per language pack, no API key required). You can also switch to **Groq Whisper API** anytime in Settings.

---

## ✨ Features

- **Offline-first local transcription (`tinyasr`)**: embedded directly in the Rust binary (no separate server/API needed).
- **Downloadable language packs**: browse, search, download, update, and remove language packs directly in Settings (with `silero-vad`, `tinylid` auto-detection, and optional `tinypar` paragraph formatting).
- **Optional Groq Cloud mode**: toggle between Local (`tinyasr`) and Cloud (`whisper-large-v3` / `whisper-large-v3-turbo`).
- **Zero external CLI dependencies**:
  - Audio capture in memory via `cpal` (no `sox`, no `/tmp/*.wav` truncation bug).
  - Clipboard via `arboard` with Wayland + X11 support (no `wl-clipboard`).
  - Auto-paste via `/dev/uinput` using `evdev` (no `ydotool` / `ydotoold` daemon). Supports both `Ctrl+V` and `Ctrl+Shift+V` (for terminals).
- **Zero-polling global trigger**: event-driven Unix domain socket (`$XDG_RUNTIME_DIR/voxl.sock`) controlled via `voxl --toggle`.
- **Autostart toggle** directly in Settings (`~/.config/autostart/voxl.desktop`).

---

## 📥 One-Command Installation

```bash
curl -fsSL https://raw.githubusercontent.com/devTarik/voxl/main/install.sh | bash
```

What `install.sh` does:
1. Detects your distro (`apt`, `dnf`, `pacman`) and architecture (`x86_64` / `aarch64`).
2. Downloads and installs the latest `.deb`, `.rpm`, or `.AppImage` from GitHub Releases.
3. Configures `/dev/uinput` permissions (`udev` rule + adds your user to the `input` group).

> **Note:** If `install.sh` newly added your user to the `input` group, log out and back in once so virtual paste permissions take effect.

---

## ⌨️ Global Keyboard Shortcut

VoxL exposes instant CLI commands over a user-scoped Unix socket:

| Command | Action |
|---|---|
| `voxl --toggle` | Start or stop recording |
| `voxl --start` | Start recording |
| `voxl --stop` | Stop recording and transcribe |
| `voxl --cancel` | Cancel active recording |
| `voxl --status` | Print `idle`, `recording`, or `transcribing` |

Bind `voxl --toggle` in your desktop environment's shortcut settings (e.g. GNOME **Settings → Keyboard → View and Customize Shortcuts → Custom Shortcuts**).

---

## 🚀 First Run

1. Launch **VoxL** and click the tray icon → **Settings**.
2. In **Local (tinyasr)** mode (default), download a language pack (for example `en, ru, uk`).
3. Choose **Auto** (and toggle which languages auto-detection may pick) or select a fixed language.
4. *(Optional)* Toggle **Launch at login** or switch to **Cloud (Groq API)** and enter your `gsk_...` key.
5. Click **Save** and press your shortcut anywhere to dictate!

---

## 🔄 Updating `tinyasr`

All `tinyasr` integration is isolated inside [`src-tauri/src/tinyasr_adapter.rs`](src-tauri/src/tinyasr_adapter.rs). The v10 source (~800 KiB, Apache-2.0) is vendored at `src-tauri/vendor/tinyasr` because the upstream git history is ~2 GB and crates.io `0.1.0` still targets model format v9.

To upgrade `tinyasr` to the latest upstream version without touching the rest of the codebase:

```bash
./scripts/update-tinyasr.sh
cd src-tauri && cargo test
```

`models.json` automatically resolves the newest model packs compatible with `tinyasr::version()`.

---

## 🛠️ Building From Source

System build dependencies on Ubuntu/Debian:
```bash
sudo apt install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libasound2-dev pkg-config build-essential
```

Build:
```bash
npm install
npm run tauri build
```

Automated `.deb`, `.rpm`, and `.AppImage` releases are built on GitHub Actions when pushing a version tag (`v*`).

---

## 📄 Licenses & Attribution

- **VoxL** is licensed under the [MIT License](LICENSE).
- Embedded speech recognition powered by [`tinyasr`](https://github.com/dkaraush/tinyasr) (Apache-2.0) and [Silero VAD](https://github.com/snakers4/silero-vad) (MIT).
