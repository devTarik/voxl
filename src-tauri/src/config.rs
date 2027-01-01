use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

pub const ENGINE_LOCAL: &str = "local";
pub const ENGINE_GROQ: &str = "groq";

pub const PASTE_CTRL_V: &str = "ctrl_v";
pub const PASTE_CTRL_SHIFT_V: &str = "ctrl_shift_v";

pub const GROQ_MODEL_V3: &str = "whisper-large-v3";

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct AppConfig {
    pub engine: String,
    pub api_key: String,
    pub groq_model: String,
    pub language: String,
    pub ui_language: String,
    pub auto_lang_candidates: Vec<String>,
    pub local_threads: usize,
    pub paste_shortcut: String,
    pub tail_delay_ms: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            engine: ENGINE_LOCAL.into(),
            api_key: String::new(),
            groq_model: GROQ_MODEL_V3.into(),
            language: "auto".into(),
            ui_language: "uk".into(),
            auto_lang_candidates: vec!["uk".into(), "en".into()],
            local_threads: 0,
            paste_shortcut: PASTE_CTRL_V.into(),
            tail_delay_ms: 250,
        }
    }
}

impl AppConfig {
    pub fn get_tray_texts(&self) -> (String, String) {
        let json_str = match self.ui_language.as_str() {
            "en" => include_str!("../../src/locales/en.json"),
            _ => include_str!("../../src/locales/uk.json"),
        };
        let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap_or_default();
        let show = parsed["traySettings"]
            .as_str()
            .unwrap_or("Settings")
            .to_string();
        let quit = parsed["trayQuit"].as_str().unwrap_or("Quit").to_string();
        (show, quit)
    }
}

pub fn config_path(app: &AppHandle) -> Result<PathBuf, String> {
    let mut path = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve config directory: {e}"))?;
    fs::create_dir_all(&path).map_err(|e| format!("Failed to create config directory: {e}"))?;
    path.push("config.json");
    Ok(path)
}

pub fn load(app: &AppHandle) -> AppConfig {
    let Ok(path) = config_path(app) else {
        return AppConfig::default();
    };
    fs::read_to_string(path)
        .ok()
        .and_then(|data| serde_json::from_str(&data).ok())
        .unwrap_or_default()
}

pub fn save(app: &AppHandle, config: &AppConfig) -> Result<(), String> {
    let path = config_path(app)?;
    let json = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    fs::write(path, json).map_err(|e| format!("Failed to write config: {e}"))?;
    Ok(())
}

fn autostart_file_path() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .ok_or_else(|| "Cannot determine XDG_CONFIG_HOME or HOME".to_string())?;
    Ok(base.join("autostart").join("voxl.desktop"))
}

pub fn is_autostart_enabled() -> bool {
    autostart_file_path().map(|p| p.exists()).unwrap_or(false)
}

pub fn set_autostart(enabled: bool) -> Result<(), String> {
    let path = autostart_file_path()?;
    if !enabled {
        if path.exists() {
            fs::remove_file(&path)
                .map_err(|e| format!("Failed to remove autostart entry: {e}"))?;
        }
        return Ok(());
    }

    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable path: {e}"))?;
    let exec_line = exe.to_string_lossy();
    let escaped_exec = if exec_line.contains(' ') {
        format!("\"{exec_line}\"")
    } else {
        exec_line.to_string()
    };

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Failed to create autostart directory: {e}"))?;
    }

    let content = format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=VoxL\n\
         Comment=Offline-first voice typing assistant\n\
         Exec={escaped_exec}\n\
         Terminal=false\n\
         X-GNOME-Autostart-enabled=true\n"
    );
    fs::write(&path, content).map_err(|e| format!("Failed to write autostart entry: {e}"))?;
    Ok(())
}
