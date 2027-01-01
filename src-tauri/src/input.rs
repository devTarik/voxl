use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use arboard::Clipboard;
use evdev::uinput::VirtualDevice;
use evdev::{AttributeSet, EventType, InputEvent, KeyCode};

use crate::config::PASTE_CTRL_SHIFT_V;

pub struct InputService {
    virtual_kb: Mutex<Option<VirtualDevice>>,
}

impl InputService {
    pub fn new() -> Self {
        Self {
            virtual_kb: Mutex::new(None),
        }
    }

    pub fn copy_to_clipboard(&self, text: &str) -> Result<(), String> {
        let mut clipboard =
            Clipboard::new().map_err(|e| format!("Failed to access clipboard: {e}"))?;
        clipboard
            .set_text(text.to_string())
            .map_err(|e| format!("Failed to write clipboard text: {e}"))?;
        Ok(())
    }

    pub fn paste_text(&self, text: &str, paste_shortcut: &str) -> Result<(), String> {
        // Keep `Clipboard` alive long enough for Wayland data-control / X11 paste handshake.
        let mut clipboard =
            Clipboard::new().map_err(|e| format!("Failed to access clipboard: {e}"))?;
        clipboard
            .set_text(text.to_string())
            .map_err(|e| format!("Failed to write clipboard text: {e}"))?;

        let mut guard = self
            .virtual_kb
            .lock()
            .map_err(|_| "Virtual keyboard mutex poisoned".to_string())?;

        if guard.is_none() {
            let device = create_virtual_keyboard()?;
            // Give udev/libinput time to register the newly created virtual keyboard.
            thread::sleep(Duration::from_millis(250));
            *guard = Some(device);
        } else {
            // Brief delay so the target app sees the updated clipboard content.
            thread::sleep(Duration::from_millis(120));
        }

        let kb = guard.as_mut().unwrap();
        let with_shift = paste_shortcut == PASTE_CTRL_SHIFT_V;
        emit_paste_combo(kb, with_shift)?;

        // Wait briefly before dropping `clipboard` so Wayland clients finish reading it.
        thread::sleep(Duration::from_millis(250));
        Ok(())
    }
}

fn create_virtual_keyboard() -> Result<VirtualDevice, String> {
    let mut keys = AttributeSet::<KeyCode>::new();
    keys.insert(KeyCode::KEY_LEFTCTRL);
    keys.insert(KeyCode::KEY_LEFTSHIFT);
    keys.insert(KeyCode::KEY_V);

    VirtualDevice::builder()
        .map_err(|e| {
            format!(
                "Cannot open /dev/uinput ({e}). Add your user to the 'input' group and install the udev rule (run install.sh)."
            )
        })?
        .name("VoxL Virtual Keyboard")
        .with_keys(&keys)
        .map_err(|e| format!("Failed to register virtual keyboard keys: {e}"))?
        .build()
        .map_err(|e| format!("Failed to build virtual keyboard device: {e}"))
}

fn key_event(code: KeyCode, value: i32) -> InputEvent {
    InputEvent::new(EventType::KEY.0, code.0, value)
}

fn emit_paste_combo(kb: &mut VirtualDevice, with_shift: bool) -> Result<(), String> {
    let mut press = vec![key_event(KeyCode::KEY_LEFTCTRL, 1)];
    if with_shift {
        press.push(key_event(KeyCode::KEY_LEFTSHIFT, 1));
    }
    press.push(key_event(KeyCode::KEY_V, 1));

    kb.emit(&press)
        .map_err(|e| format!("Failed to emit key press: {e}"))?;
    thread::sleep(Duration::from_millis(25));

    let mut release = vec![key_event(KeyCode::KEY_V, 0)];
    if with_shift {
        release.push(key_event(KeyCode::KEY_LEFTSHIFT, 0));
    }
    release.push(key_event(KeyCode::KEY_LEFTCTRL, 0));

    kb.emit(&release)
        .map_err(|e| format!("Failed to emit key release: {e}"))?;
    Ok(())
}
