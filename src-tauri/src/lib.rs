use std::process::{Command, Child, Stdio};
use std::sync::Mutex;
use std::path::{Path, PathBuf};
use std::fs;
use std::io::Write;
use tauri::{Manager, AppHandle, WebviewWindow};
use tauri::tray::{TrayIconBuilder};
use tauri::menu::{Menu, MenuItem};
use serde::{Serialize, Deserialize};
use reqwest::Client;
use reqwest::multipart;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct AppConfig {
    pub api_key: String,
    pub language: String,
    pub ui_language: String,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_key: "".into(),
            language: "auto".into(),
            ui_language: "uk".into(),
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
        let show = parsed["traySettings"].as_str().unwrap_or("Settings").to_string();
        let quit = parsed["trayQuit"].as_str().unwrap_or("Quit").to_string();
        (show, quit)
    }
}

struct AppState {
    process: Mutex<Option<Child>>,
    ydotool_process: Mutex<Option<Child>>,
    is_recording: Mutex<bool>,
    config: Mutex<AppConfig>,
}

fn get_config_path(app: &AppHandle) -> PathBuf {
    let mut path = app.path().app_config_dir().expect("Failed to resolve application configuration directory");
    let _ = fs::create_dir_all(&path);
    path.push("config.json");
    path
}

#[tauri::command]
fn load_config(app: AppHandle) -> AppConfig {
    let path = get_config_path(&app);
    if let Ok(data) = fs::read_to_string(path) {
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        AppConfig::default()
    }
}

#[tauri::command]
fn save_config(app: AppHandle, config: AppConfig, state: tauri::State<'_, AppState>) {
    let path = get_config_path(&app);
    if let Ok(json) = serde_json::to_string_pretty(&config) {
        let _ = fs::write(path, json);

        {
            let mut current_config = state.config.lock().unwrap();
            *current_config = config.clone();
        }

        if let Some(tray) = app.tray_by_id("main") {
            let (show_text, quit_text) = config.get_tray_texts();

            if let Ok(quit_i) = MenuItem::with_id(&app, "quit", quit_text, true, None::<&str>) {
                if let Ok(show_i) = MenuItem::with_id(&app, "show", show_text, true, None::<&str>) {
                    if let Ok(menu) = Menu::with_items(&app, &[&show_i, &quit_i]) {
                        let _ = tray.set_menu(Some(menu));
                    }
                }
            }
        }
    }
}

#[tauri::command]
fn drag_window(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
fn close_window(window: WebviewWindow) {
    let _ = window.hide();
}

async fn handle_trigger(app: AppHandle, state: tauri::State<'_, AppState>) {
    let was_recording: bool;
    {
        let mut is_rec_guard = state.is_recording.lock().unwrap();
        was_recording = *is_rec_guard;
        *is_rec_guard = !was_recording;
    }

    let tray = app.tray_by_id("main").expect("System tray icon instance not found");

    if !was_recording {
        let _ = tray.set_icon(Some(tauri::image::Image::from_bytes(include_bytes!("../icons/tray-rec.png")).unwrap()));

        let child = Command::new("rec")
            .args(["-q", "-c", "1", "-r", "16000", "/tmp/voice_input.wav"])
            .spawn()
            .expect("Failed to spawn audio recording process (rec)");
        *state.process.lock().unwrap() = Some(child);
    } else {
        let _ = tray.set_icon(Some(tauri::image::Image::from_bytes(include_bytes!("../icons/tray-idle.png")).unwrap()));

        if let Some(mut child) = state.process.lock().unwrap().take() {
            let _ = child.kill();
        }

        let config = state.config.lock().unwrap().clone();
        if config.api_key.is_empty() { 
            println!("API key is missing in application configuration!");
            return; 
        }

        let client = Client::new();
        if let Ok(file_content) = fs::read("/tmp/voice_input.wav") {
            let mut form = multipart::Form::new()
                .text("model", "whisper-large-v3")
                .part("file", multipart::Part::bytes(file_content).file_name("audio.wav"));

            if config.language != "auto" {
                form = form.text("language", config.language);
            }

            if let Ok(resp) = client.post("https://api.groq.com/openai/v1/audio/transcriptions")
                .header("Authorization", format!("Bearer {}", config.api_key))
                .multipart(form).send().await {
                if let Ok(json) = resp.json::<serde_json::Value>().await {
                    let text = json["text"].as_str().unwrap_or("").trim().to_string();
                    if !text.is_empty() {
                        let _ = Command::new("wl-copy").stdin(Stdio::piped()).spawn().and_then(|mut c| {
                            c.stdin.as_mut().unwrap().write_all(text.as_bytes()).ok();
                            c.wait()
                        });
                        tokio::time::sleep(std::time::Duration::from_millis(600)).await;
                        let _ = Command::new("ydotool").args(["key", "29:1", "47:1", "47:0", "29:0"]).spawn();
                    }
                }
            }
        }
    }
}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();

            let socket_path = "/run/user/1000/.ydotool_socket";
            let _ = fs::remove_file(socket_path);

            let ydotoold_child = Command::new("ydotoold")
                .args(["--socket-path", socket_path])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .ok();

            let initial_config = load_config(handle.clone());

            let (show_text, quit_text) = initial_config.get_tray_texts();

            app.manage(AppState {
                process: Mutex::new(None),
                ydotool_process: Mutex::new(ydotoold_child),
                is_recording: Mutex::new(false),
                config: Mutex::new(initial_config),
            });

            let quit_i = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, "show", show_text, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let _tray = TrayIconBuilder::with_id("main")
                .icon(tauri::image::Image::from_bytes(include_bytes!("../icons/tray-idle.png")).unwrap())
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => {
                        let state = app.state::<AppState>();
                        if let Some(mut child) = state.ydotool_process.lock().unwrap().take() {
                            let _ = child.kill();
                        }
                        app.exit(0);
                    },
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    },
                    _ => (),
                })
                .build(app)?;

            tauri::async_runtime::spawn(async move {
                let trigger = Path::new("/tmp/voice_trigger");
                loop {
                    if trigger.exists() {
                        let _ = fs::remove_file(trigger);
                        let state = handle.state::<AppState>();
                        handle_trigger(handle.clone(), state).await;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![load_config, save_config, drag_window, close_window])
        .run(tauri::generate_context!())
        .expect("Tauri runtime initialization panicking execution failure");
}