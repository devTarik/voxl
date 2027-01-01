mod audio;
mod config;
mod input;
mod ipc;
mod models;
mod notify;
mod shortcut;
mod tinyasr_adapter;
mod transcribe;

use std::fs;
use std::sync::{Arc, Mutex};
use std::time::Instant;

#[cfg(target_os = "linux")]
use gdk::{EventType, ModifierType};
#[cfg(target_os = "linux")]
use glib::Propagation;
#[cfg(target_os = "linux")]
use gtk::prelude::WidgetExt;
use serde::Serialize;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WebviewWindow};
use tokio::sync::mpsc::{self, UnboundedSender};
#[cfg(target_os = "linux")]
use webkit2gtk::WebViewExt;

use crate::audio::AudioRecorder;
use crate::config::{AppConfig, ENGINE_GROQ};
use crate::input::InputService;
use crate::models::ModelPackInfo;
use crate::shortcut::ShortcutStatus;
use crate::transcribe::TranscriptionService;

pub use crate::ipc::{
    CMD_CANCEL, CMD_START, CMD_STATUS, CMD_STOP, CMD_TOGGLE, send_cli_command,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RecorderPhase {
    Idle,
    Recording,
    Stopping,
}

impl RecorderPhase {
    fn as_str(self) -> &'static str {
        match self {
            RecorderPhase::Idle => "idle",
            RecorderPhase::Recording => "recording",
            RecorderPhase::Stopping => "stopping",
        }
    }
}

struct TranscribeJob {
    config: AppConfig,
    samples: Vec<f32>,
}

struct AppState {
    phase: Mutex<RecorderPhase>,
    config: Mutex<AppConfig>,
    recorder: Arc<AudioRecorder>,
    transcriber: Arc<TranscriptionService>,
    job_tx: UnboundedSender<TranscribeJob>,
}

fn set_tray_icon(app: &AppHandle, recording: bool) {
    if let Some(tray) = app.tray_by_id("main") {
        let bytes: &[u8] = if recording {
            include_bytes!("../icons/tray-rec.png")
        } else {
            include_bytes!("../icons/tray-idle.png")
        };
        if let Ok(image) = tauri::image::Image::from_bytes(bytes) {
            let _ = tray.set_icon(Some(image));
        }
    }
}

fn refresh_tray_menu(app: &AppHandle, cfg: &AppConfig) {
    if let Some(tray) = app.tray_by_id("main") {
        let (show_text, quit_text) = cfg.get_tray_texts();
        if let Ok(quit_i) = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>) {
            if let Ok(show_i) = MenuItem::with_id(app, "show", show_text, true, None::<&str>) {
                if let Ok(menu) = Menu::with_items(app, &[&show_i, &quit_i]) {
                    let _ = tray.set_menu(Some(menu));
                }
            }
        }
    }
}

async fn start_recording(app: &AppHandle, state: &AppState) -> String {
    {
        let mut phase = state.phase.lock().unwrap();
        if *phase != RecorderPhase::Idle {
            return format!("busy:{}", phase.as_str());
        }
        *phase = RecorderPhase::Recording;
    }

    match state.recorder.start() {
        Ok(()) => {
            set_tray_icon(app, true);
            "recording".into()
        }
        Err(err) => {
            *state.phase.lock().unwrap() = RecorderPhase::Idle;
            set_tray_icon(app, false);
            notify::notify_error("VoxL — Microphone Error", &err);
            format!("error:{err}")
        }
    }
}

async fn stop_and_transcribe(app: AppHandle, state: &AppState) -> String {
    let config = {
        let mut phase = state.phase.lock().unwrap();
        if *phase != RecorderPhase::Recording {
            return format!("ignored:{}", phase.as_str());
        }
        *phase = RecorderPhase::Stopping;
        state.config.lock().unwrap().clone()
    };

    set_tray_icon(&app, false);

    let recorder = Arc::clone(&state.recorder);
    let job_tx = state.job_tx.clone();
    let tail_delay_ms = config.tail_delay_ms;

    // Release the microphone back to `Idle` right after `recorder.stop()` completes,
    // while transcription + paste run sequentially in the FIFO background worker.
    let app_for_task = app.clone();
    tauri::async_runtime::spawn(async move {
        let samples_res =
            tokio::task::spawn_blocking(move || recorder.stop(tail_delay_ms)).await;

        // Mic is now completely free — user can immediately start the next dictation.
        *app_for_task.state::<AppState>().phase.lock().unwrap() = RecorderPhase::Idle;

        let samples = match samples_res {
            Ok(Ok(s)) => s,
            Ok(Err(err)) => {
                notify::notify_error("VoxL — Audio Error", &err);
                return;
            }
            Err(err) => {
                notify::notify_error("VoxL — Audio Error", &format!("Capture task failed: {err}"));
                return;
            }
        };

        if let Err(err) = job_tx.send(TranscribeJob { config, samples }) {
            notify::notify_error(
                "VoxL — Transcription Error",
                &format!("Transcription queue closed: {err}"),
            );
        }
    });

    "stopping".into()
}

async fn cancel_recording(app: &AppHandle, state: &AppState) -> String {
    let was_recording = {
        let mut phase = state.phase.lock().unwrap();
        if *phase == RecorderPhase::Recording {
            *phase = RecorderPhase::Idle;
            true
        } else {
            false
        }
    };

    if was_recording {
        state.recorder.cancel();
        set_tray_icon(app, false);
        "cancelled".into()
    } else {
        "ignored".into()
    }
}

async fn handle_ipc_command(app: AppHandle, cmd: String) -> String {
    let state = app.state::<AppState>();
    match cmd.as_str() {
        CMD_TOGGLE => {
            let phase = *state.phase.lock().unwrap();
            match phase {
                RecorderPhase::Idle => start_recording(&app, &state).await,
                RecorderPhase::Recording => stop_and_transcribe(app.clone(), &state).await,
                RecorderPhase::Stopping => "busy:stopping".into(),
            }
        }
        CMD_START => start_recording(&app, &state).await,
        CMD_STOP => stop_and_transcribe(app.clone(), &state).await,
        CMD_CANCEL => cancel_recording(&app, &state).await,
        CMD_STATUS => state.phase.lock().unwrap().as_str().into(),
        other => format!("error:unknown_command:{other}"),
    }
}

#[tauri::command]
fn load_config(app: AppHandle) -> AppConfig {
    config::load(&app)
}

#[tauri::command]
fn save_config(
    app: AppHandle,
    config: AppConfig,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    config::save(&app, &config)?;

    if config.engine == ENGINE_GROQ {
        state.transcriber.unload_local();
    }

    *state.config.lock().unwrap() = config.clone();
    refresh_tray_menu(&app, &config);
    Ok(())
}

#[tauri::command]
fn get_autostart() -> bool {
    config::is_autostart_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<(), String> {
    config::set_autostart(enabled)
}

#[tauri::command]
fn get_shortcut_status() -> ShortcutStatus {
    shortcut::get_status()
}

#[tauri::command]
fn set_shortcut(binding: String) -> Result<ShortcutStatus, String> {
    shortcut::set_shortcut(&binding)
}

#[tauri::command]
fn remove_shortcut() -> Result<ShortcutStatus, String> {
    shortcut::remove_shortcut()
}

#[tauri::command]
fn get_status(state: tauri::State<'_, AppState>) -> String {
    state.phase.lock().unwrap().as_str().to_string()
}

#[derive(Serialize)]
struct AppInfo {
    version: String,
    tinyasr_version: u32,
    socket_path: String,
    uinput_ready: bool,
}

#[tauri::command]
fn get_app_info() -> AppInfo {
    let uinput_ready = fs::OpenOptions::new()
        .write(true)
        .open("/dev/uinput")
        .is_ok();
    AppInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        tinyasr_version: tinyasr_adapter::supported_version(),
        socket_path: ipc::socket_path().to_string_lossy().to_string(),
        uinput_ready,
    }
}

#[tauri::command]
fn get_tinyasr_version() -> u32 {
    tinyasr_adapter::supported_version()
}

#[tauri::command]
async fn list_model_packs(
    app: AppHandle,
    force_refresh: bool,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<ModelPackInfo>, String> {
    models::list_packs(&app, state.transcriber.http_client(), force_refresh).await
}

#[tauri::command]
async fn download_model_pack(
    app: AppHandle,
    pack_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<ModelPackInfo, String> {
    models::download_pack(&app, state.transcriber.http_client(), &pack_id).await
}

#[tauri::command]
fn delete_model_pack(
    app: AppHandle,
    pack_id: String,
    state: tauri::State<'_, AppState>,
) -> Result<(), String> {
    state.transcriber.unload_local();
    models::delete_pack(&app, &pack_id)
}

#[tauri::command]
fn copy_text(text: String) -> Result<(), String> {
    InputService::new().copy_to_clipboard(&text)
}

#[tauri::command]
fn drag_window(window: WebviewWindow) {
    let _ = window.start_dragging();
}

#[tauri::command]
fn close_window(window: WebviewWindow) {
    let _ = window.hide();
}

#[cfg(target_os = "linux")]
fn disable_webview_zoom(window: &WebviewWindow) {
    let _ = window.with_webview(|platform_webview| {
        let wv = platform_webview.inner();
        wv.set_zoom_level(1.0);
        wv.connect_zoom_level_notify(|view| {
            if (view.zoom_level() - 1.0).abs() > f64::EPSILON {
                view.set_zoom_level(1.0);
            }
        });
        wv.connect_event(|_, event| {
            if event.event_type() == EventType::TouchpadPinch {
                return Propagation::Stop;
            }
            if event.event_type() == EventType::Scroll
                && event
                    .state()
                    .is_some_and(|s| s.contains(ModifierType::CONTROL_MASK))
            {
                return Propagation::Stop;
            }
            Propagation::Proceed
        });
    });
}

#[cfg(not(target_os = "linux"))]
fn disable_webview_zoom(_window: &WebviewWindow) {}

pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let handle = app.handle().clone();
            if let Some(main_window) = app.get_webview_window("main") {
                disable_webview_zoom(&main_window);
            }
            let initial_config = config::load(&handle);
            let (show_text, quit_text) = initial_config.get_tray_texts();

            let transcriber = Arc::new(TranscriptionService::new());
            let input = Arc::new(InputService::new());
            let (job_tx, mut job_rx) = mpsc::unbounded_channel::<TranscribeJob>();

            let worker_app = handle.clone();
            let worker_transcriber = Arc::clone(&transcriber);
            let worker_input = Arc::clone(&input);
            tauri::async_runtime::spawn(async move {
                while let Some(job) = job_rx.recv().await {
                    let tx_start = Instant::now();
                    match worker_transcriber
                        .transcribe(&worker_app, &job.config, job.samples)
                        .await
                    {
                        Ok(text) if !text.is_empty() => {
                            let tx_ms = tx_start.elapsed().as_millis();
                            let paste_start = Instant::now();
                            let paste_shortcut = job.config.paste_shortcut.clone();
                            let input_for_task = Arc::clone(&worker_input);
                            let paste_res = tokio::task::spawn_blocking(move || {
                                input_for_task.paste_text(&text, &paste_shortcut)
                            })
                            .await;
                            let paste_ms = paste_start.elapsed().as_millis();
                            eprintln!(
                                "[VoxL] engine={} transcribed={}ms pasted={}ms",
                                job.config.engine, tx_ms, paste_ms
                            );

                            match paste_res {
                                Ok(Ok(())) => {}
                                Ok(Err(err)) => {
                                    notify::notify_warning("VoxL — Paste Error", &err);
                                }
                                Err(err) => {
                                    notify::notify_warning(
                                        "VoxL — Paste Error",
                                        &format!("Input task failed: {err}"),
                                    );
                                }
                            }
                        }
                        Ok(_) => {}
                        Err(err) => {
                            notify::notify_error("VoxL — Transcription Error", &err);
                        }
                    }
                }
            });

            app.manage(AppState {
                phase: Mutex::new(RecorderPhase::Idle),
                config: Mutex::new(initial_config),
                recorder: Arc::new(AudioRecorder::new()),
                transcriber,
                job_tx,
            });

            let quit_i = MenuItem::with_id(app, "quit", quit_text, true, None::<&str>)?;
            let show_i = MenuItem::with_id(app, "show", show_text, true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_i, &quit_i])?;

            let _tray = TrayIconBuilder::with_id("main")
                .icon(tauri::image::Image::from_bytes(include_bytes!(
                    "../icons/tray-idle.png"
                ))?)
                .menu(&menu)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "quit" => {
                        let state = app.state::<AppState>();
                        state.recorder.cancel();
                        state.transcriber.unload_local();
                        ipc::cleanup_socket();
                        app.exit(0);
                    }
                    "show" => {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                        }
                    }
                    _ => (),
                })
                .build(app)?;

            let ipc_handle = handle.clone();
            if let Err(err) = ipc::start_server(move |cmd| {
                handle_ipc_command(ipc_handle.clone(), cmd)
            }) {
                notify::notify_error("VoxL — IPC Error", &err);
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            load_config,
            save_config,
            get_autostart,
            set_autostart,
            get_shortcut_status,
            set_shortcut,
            remove_shortcut,
            get_status,
            get_app_info,
            get_tinyasr_version,
            list_model_packs,
            download_model_pack,
            delete_model_pack,
            copy_text,
            drag_window,
            close_window
        ])
        .run(tauri::generate_context!())
        .expect("Failed to initialize VoxL runtime");
}
