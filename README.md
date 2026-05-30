# VoxL 🎙️✨

[![Tauri](https://img.shields.io/badge/Tauri-v2-FFC131?logo=tauri&logoColor=white)](https://tauri.app/)
[![React](https://img.shields.io/badge/React-v19-%2361DAFB?logo=react&logoColor=white)](https://react.dev/)
[![Groq](https://img.shields.io/badge/Groq-Whisper--large--v3-orange?logo=openai&logoColor=white)](https://groq.com/)
[![OS](https://img.shields.io/badge/OS-Linux-E34F26?logo=linux&logoColor=white)](https://kernel.org/)
[![License: MIT](https://img.shields.io/badge/License-MIT-green.svg)](https://opensource.org/licenses/MIT)

**VoxL** is an ultra-lightweight, lightning-fast voice typing (dictation) assistant for Linux desktop environments (compatible with both **Wayland** and **X11**). It captures speech, sends it to the high-accuracy **Groq Whisper-large-v3 API** for real-time transcription, copies the text to the clipboard, and automatically types it into the active cursor of any application using `ydotool`.

> 🔑 **Mandatory Requirement:** 
> VoxL is powered by the Groq Whisper API. To use this application, **you must have a Groq API Key**, which requires a free registration on the [Groq Portal](https://groq.com/). The application will not function without a valid key.

---

## 📥 Pre-built Releases

You can download pre-compiled installation packages (such as `.rpm` for Fedora/RHEL, `.deb` for Ubuntu/Debian, or universal standalone `.AppImage` files) directly from the **Releases** section of this repository.

Simply click on the **Releases** tab in the sidebar of your project, select the latest version tag, and download the compiled archive corresponding to your Linux environment.

---

## 🌟 Features

*   **Global Keyboard Trigger**: Start and stop voice recording instantly using a system-wide hotkey.
*   **High-Accuracy AI Transcription**: Supports English, Ukrainian, and multiple other languages with stellar accuracy.
*   **Universal Auto-Typing**: Directly injects the text into any active window or text area (using `ydotool` input emulation).
*   **Zero Background Overhead**: Consumes CPU and RAM only during active voice transcription.
*   **Premium Dark UI**: A sleek, minimal controls dashboard built with Tauri and React.

### 🌐 Supported Languages (Auto-Detection Mode)

When set to **Auto** mode, VoxL dynamically detects and transcribes speech in real time. It fully supports:

*   **uk** — Ukrainian (Українська)
*   **en** — English
*   **pl** — Polish (Polski)
*   **de** — German (Deutsch)
*   **fr** — French (Français)
*   **it** — Italian (Italiano)
*   **es** — Spanish (Español)
*   **ro** — Romanian (Română)
*   **cs** — Czech (Čeština)
*   **sk** — Slovak (Slovenčina)
*   **hu** — Hungarian (Magyar)
*   **bg** — Bulgarian (Български)
*   **tr** — Turkish (Türkçe)
*   **pt** — Portuguese (Português)
*   **zh** — Chinese (中文)
*   **ja** — Japanese (日本語)
*   **ko** — Korean (한국어)
*   **ar** — Arabic (العربية)
*   **hi** — Hindi (हिन्दी)
*   **id** — Indonesian (Bahasa Indonesia)
*   **nl** — Dutch (Nederlands)
*   **sv** — Swedish (Svenska)
*   **no** — Norwegian (Norsk)
*   **da** — Danish (Dansk)
*   **fi** — Finnish (Suomi)
*   **he** — Hebrew (עברית)
*   **vi** — Vietnamese (Tiếng Việt)

---

## 📥 Installation & Quick Start

Follow this comprehensive guide to get **VoxL** up and running on your Linux desktop.

---

### 1. Install System Dependencies

VoxL requires three standard Linux utility packages to record audio, manage clipboard injection, and emulate virtual keyboard keystrokes:
*   **`sox`** — Captures raw audio via the `rec` utility.
*   **`wl-clipboard`** — Manages clipboard injection under Wayland desktop sessions.
*   **`ydotool`** — Performs virtual typing emulation to write text into the active window.

Run the appropriate command for your Linux distribution:

**🔵 Ubuntu / Debian:**
```bash
sudo apt update && sudo apt install -y sox libsox-fmt-all wl-clipboard ydotool
```

**🟢 Fedora:**
```bash
sudo dnf install -y sox wl-clipboard ydotool
```

**🔴 Arch Linux:**
```bash
sudo pacman -S --needed sox wl-clipboard ydotool
```

---

### 2. Configure `ydotool` for Non-Root Access

`ydotool` simulates typing by writing keystrokes directly to the virtual input kernel device (`/dev/uinput`). By default, Linux restricts access to this device. Follow these simple steps to allow non-root execution:

1. **Add your user account to the standard `input` group:**
   ```bash
   sudo usermod -aG input $USER
   ```

---

### 3. Configure the Global Keyboard Shortcut

VoxL listens for changes to a temporary system file located at `/tmp/voice_trigger` to control when voice recording starts and stops.

You need to bind this file trigger to a global system hotkey:

1. Open your system's keyboard configuration settings (e.g., in GNOME: **Settings > Keyboard > View and Customize Shortcuts > Custom Shortcuts**).
2. Create a new custom shortcut with these parameters:
   * **Name:** `VoxL Voice Trigger`
   * **Command:** `touch /tmp/voice_trigger`
   * **Shortcut Key:** Choose a comfortable global hotkey (e.g., `Pause`, `Scroll Lock`, or `Super + V`).
3. Save the shortcut.

> ⚠️ **Important:**
> Pressing your configured hotkey acts as a toggle: press it once to **start recording**, speak your message, and press it again to **stop recording** and inject your text.

---

### 4. First-Run Activation & Settings

To complete the setup and start using the app:

1. Launch **VoxL** from your application menu or desktop launcher.
2. Locate the VoxL tray icon in your system status bar.
3. Click the icon and select **Settings** (or **Налаштування**).
4. Enter your personal **Groq API Key** (starts with `gsk_...`).
   * **How to get a key:** Sign up for an account on the [Groq Portal](https://groq.com/). Once logged in, navigate to the **Groq Console > API Keys** dashboard and click **Create API Key**.
5. Choose your preferred UI language and speech recognition language.
6. Click **Save** to apply the configuration.

You're all set! Just press your hotkey anywhere to dictate and auto-type instantly!

---

## 🛠️ Building From Source

```bash
# 1. Install frontend dependencies
npm install

# 2. Build the Tauri desktop app
npm run tauri build
```
The compiled release files (`.rpm`, `.deb` packages, and standalone `.AppImage` files) will be created inside the `src-tauri/target/release/bundle/` directory.

---

## 📄 License

This project is licensed under the **MIT License**. See the [LICENSE](LICENSE) file for more details.
