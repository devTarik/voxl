use std::env;
use std::process::Command;

use serde::Serialize;

const MEDIA_KEYS_SCHEMA: &str = "org.gnome.settings-daemon.plugins.media-keys";
const CUSTOM_KEYBINDINGS_KEY: &str = "custom-keybindings";
const CUSTOM_KEYBINDING_SCHEMA: &str =
    "org.gnome.settings-daemon.plugins.media-keys.custom-keybinding";
const VOXL_SLOT_PATH: &str =
    "/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/voxl/";
const VOXL_SHORTCUT_NAME: &str = "VoxL Voice Trigger";

#[derive(Debug, Clone, Serialize)]
pub struct ShortcutStatus {
    pub supported: bool,
    pub desktop: String,
    pub binding: String,
    pub command: String,
    pub trigger_command: String,
}

fn current_desktop() -> String {
    env::var("XDG_CURRENT_DESKTOP").unwrap_or_default()
}

fn is_gnome_supported() -> bool {
    let desktop = current_desktop().to_ascii_lowercase();
    if !desktop.contains("gnome") {
        return false;
    }
    Command::new("gsettings")
        .args(["get", MEDIA_KEYS_SCHEMA, CUSTOM_KEYBINDINGS_KEY])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn trigger_command() -> String {
    match env::current_exe() {
        Ok(exe) => {
            let s = exe.to_string_lossy();
            if s.contains(' ') {
                format!("\"{s}\" --toggle")
            } else {
                format!("{s} --toggle")
            }
        }
        Err(_) => "voxl --toggle".into(),
    }
}

fn gsettings_get(schema: &str, key: &str) -> Result<String, String> {
    let output = Command::new("gsettings")
        .args(["get", schema, key])
        .output()
        .map_err(|e| format!("Failed to invoke gsettings: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn gsettings_set(schema: &str, key: &str, value: &str) -> Result<(), String> {
    let output = Command::new("gsettings")
        .args(["set", schema, key, value])
        .output()
        .map_err(|e| format!("Failed to invoke gsettings: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    Ok(())
}

fn gsettings_reset(schema: &str, key: &str) {
    let _ = Command::new("gsettings")
        .args(["reset", schema, key])
        .output();
}

/// Parses a GVariant string array like `@as []` or `['foo', 'bar']`.
fn parse_gvariant_str_array(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let Some(start) = trimmed.find('[') else {
        return Vec::new();
    };
    let Some(end) = trimmed.rfind(']') else {
        return Vec::new();
    };
    if end <= start + 1 {
        return Vec::new();
    }
    let inner = &trimmed[start + 1..end];
    inner
        .split(',')
        .map(|item| item.trim().trim_matches('\'').trim_matches('"').to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

fn format_gvariant_str_array(items: &[String]) -> String {
    if items.is_empty() {
        return "@as []".into();
    }
    let quoted: Vec<String> = items
        .iter()
        .map(|s| format!("'{}'", s.replace('\'', "")))
        .collect();
    format!("[{}]", quoted.join(", "))
}

fn strip_gvariant_string(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() >= 2 && trimmed.starts_with('\'') && trimmed.ends_with('\'') {
        trimmed[1..trimmed.len() - 1].to_string()
    } else {
        trimmed.to_string()
    }
}

fn voxl_slot_schema() -> String {
    format!("{CUSTOM_KEYBINDING_SCHEMA}:{VOXL_SLOT_PATH}")
}

pub fn get_status() -> ShortcutStatus {
    let desktop = current_desktop();
    let trigger = trigger_command();
    let supported = is_gnome_supported();
    if !supported {
        return ShortcutStatus {
            supported: false,
            desktop,
            binding: String::new(),
            command: String::new(),
            trigger_command: trigger,
        };
    }

    let list_raw = gsettings_get(MEDIA_KEYS_SCHEMA, CUSTOM_KEYBINDINGS_KEY).unwrap_or_default();
    let entries = parse_gvariant_str_array(&list_raw);
    if !entries.iter().any(|p| p == VOXL_SLOT_PATH) {
        return ShortcutStatus {
            supported: true,
            desktop,
            binding: String::new(),
            command: String::new(),
            trigger_command: trigger,
        };
    }

    let slot = voxl_slot_schema();
    let binding = gsettings_get(&slot, "binding")
        .map(|s| strip_gvariant_string(&s))
        .unwrap_or_default();
    let command = gsettings_get(&slot, "command")
        .map(|s| strip_gvariant_string(&s))
        .unwrap_or_default();

    ShortcutStatus {
        supported: true,
        desktop,
        binding,
        command,
        trigger_command: trigger,
    }
}

pub fn set_shortcut(binding: &str) -> Result<ShortcutStatus, String> {
    let binding = binding.trim();
    if binding.is_empty() {
        return Err("Hotkey binding cannot be empty".into());
    }
    if !is_gnome_supported() {
        return Err(
            "Automatic global shortcut registration is currently supported on GNOME only.".into(),
        );
    }

    let list_raw = gsettings_get(MEDIA_KEYS_SCHEMA, CUSTOM_KEYBINDINGS_KEY)?;
    let mut entries = parse_gvariant_str_array(&list_raw);
    if !entries.iter().any(|p| p == VOXL_SLOT_PATH) {
        entries.push(VOXL_SLOT_PATH.to_string());
        gsettings_set(
            MEDIA_KEYS_SCHEMA,
            CUSTOM_KEYBINDINGS_KEY,
            &format_gvariant_str_array(&entries),
        )?;
    }

    let slot = voxl_slot_schema();
    let cmd = trigger_command();
    gsettings_set(&slot, "name", VOXL_SHORTCUT_NAME)?;
    gsettings_set(&slot, "command", &cmd)?;
    gsettings_set(&slot, "binding", binding)?;

    Ok(get_status())
}

pub fn remove_shortcut() -> Result<ShortcutStatus, String> {
    if !is_gnome_supported() {
        return Err(
            "Automatic global shortcut registration is currently supported on GNOME only.".into(),
        );
    }

    let list_raw = gsettings_get(MEDIA_KEYS_SCHEMA, CUSTOM_KEYBINDINGS_KEY)?;
    let entries: Vec<String> = parse_gvariant_str_array(&list_raw)
        .into_iter()
        .filter(|p| p != VOXL_SLOT_PATH)
        .collect();
    gsettings_set(
        MEDIA_KEYS_SCHEMA,
        CUSTOM_KEYBINDINGS_KEY,
        &format_gvariant_str_array(&entries),
    )?;

    let slot = voxl_slot_schema();
    gsettings_reset(&slot, "name");
    gsettings_reset(&slot, "command");
    gsettings_reset(&slot, "binding");

    Ok(get_status())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_gvariant_arrays() {
        assert_eq!(parse_gvariant_str_array("@as []"), Vec::<String>::new());
        assert_eq!(parse_gvariant_str_array("[]"), Vec::<String>::new());

        let parsed = parse_gvariant_str_array(
            "['/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/']",
        );
        assert_eq!(
            parsed,
            vec!["/org/gnome/settings-daemon/plugins/media-keys/custom-keybindings/custom0/"]
        );

        let mut next = parsed;
        next.push(VOXL_SLOT_PATH.into());
        let formatted = format_gvariant_str_array(&next);
        assert_eq!(parse_gvariant_str_array(&formatted), next);
    }
}
