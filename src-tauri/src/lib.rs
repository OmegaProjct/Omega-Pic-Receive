mod clipboard_watcher;
mod config;
mod hotkey;
mod updater;

use clipboard_watcher::{
    current_clipboard_sequence, save_rgba_as_png_atomic, try_read_clipboard_image, PollDecision,
    WatchSession,
};
use config::{
    config_file_path, default_save_dir, ensure_writable_dir, load_config_from_path,
    save_config_to_path, AppConfig, HotkeyConfig,
};
use hotkey::{format_hotkey, start_keyboard_hook, HotkeyEvent, HotkeyRuntimeConfig, SharedHotkeyState};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, State, WindowEvent};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;
use updater::{UpdateInfo, UpdateManager, UpdateStatus};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedShotInfo {
    pub file_name: String,
    pub full_path: String,
    pub saved_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppStateSnapshot {
    pub config: AppConfig,
    pub default_save_dir: String,
    pub config_error: Option<String>,
    pub watching_active: bool,
    pub watching_remaining_secs: u64,
    pub recording_hotkey: bool,
    pub last_saved: Option<SavedShotInfo>,
    pub last_error: Option<String>,
    pub hook_error: Option<String>,
    pub saved_count: u64,
    pub update_info: UpdateInfo,
}

pub struct AppRuntime {
    pub config: Mutex<AppConfig>,
    pub config_error: Mutex<Option<String>>,
    pub shared_hotkey: SharedHotkeyState,
    pub watching_remaining_secs: Mutex<u64>,
    pub last_saved: Mutex<Option<SavedShotInfo>>,
    pub last_error: Mutex<Option<String>>,
    pub hook_error: Mutex<Option<String>>,
    pub saved_count: Mutex<u64>,
    pub updater: Arc<UpdateManager>,
    pub pause_menu_item: Mutex<Option<MenuItem<tauri::Wry>>>,
}

impl AppRuntime {
    fn snapshot(&self) -> AppStateSnapshot {
        let cfg = self.config.lock().unwrap().clone();
        let remaining = *self.watching_remaining_secs.lock().unwrap();
        let recording_hotkey = self.shared_hotkey.lock().unwrap().recording;
        AppStateSnapshot {
            config: cfg,
            default_save_dir: default_save_dir().to_string_lossy().to_string(),
            config_error: self.config_error.lock().unwrap().clone(),
            watching_active: remaining > 0,
            watching_remaining_secs: remaining,
            recording_hotkey,
            last_saved: self.last_saved.lock().unwrap().clone(),
            last_error: self.last_error.lock().unwrap().clone(),
            hook_error: self.hook_error.lock().unwrap().clone(),
            saved_count: *self.saved_count.lock().unwrap(),
            update_info: self.updater.get_info(),
        }
    }
}

fn emit_state(app: &AppHandle) {
    let runtime = app.state::<Arc<AppRuntime>>();
    let snap = runtime.snapshot();
    let _ = app.emit("app-state-changed", snap);
}

fn show_main_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

fn sync_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    if enabled {
        manager
            .enable()
            .map_err(|e| format!("Autostart konnte nicht aktiviert werden: {}", e))?;
    } else {
        let is_on = manager.is_enabled().unwrap_or(false);
        if is_on {
            manager
                .disable()
                .map_err(|e| format!("Autostart konnte nicht deaktiviert werden: {}", e))?;
        }
    }
    Ok(())
}

fn persist_config(runtime: &AppRuntime, new_cfg: AppConfig) -> Result<AppConfig, String> {
    let path = config_file_path()?;
    let clean = new_cfg.normalized();
    save_config_to_path(&path, &clean)?;
    *runtime.config.lock().unwrap() = clean.clone();
    *runtime.config_error.lock().unwrap() = None;
    {
        let mut hk = runtime.shared_hotkey.lock().unwrap();
        hk.hotkey = clean.hotkey.clone();
        hk.paused = clean.listening_paused;
    }
    if let Some(item) = runtime.pause_menu_item.lock().unwrap().as_ref() {
        let label = if clean.listening_paused {
            "Überwachung fortsetzen"
        } else {
            "Überwachung pausieren"
        };
        let _ = item.set_text(label);
    }
    Ok(clean)
}

#[tauri::command]
fn get_app_state(state: State<'_, Arc<AppRuntime>>) -> AppStateSnapshot {
    state.snapshot()
}

#[tauri::command]
fn complete_setup(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
    save_dir: String,
    autostart_enabled: bool,
) -> Result<AppStateSnapshot, String> {
    let verified_dir = ensure_writable_dir(&PathBuf::from(save_dir.trim()))?;
    sync_autostart(&app, autostart_enabled)?;

    let mut cfg = state.config.lock().unwrap().clone();
    cfg.setup_completed = true;
    cfg.save_dir = verified_dir.to_string_lossy().to_string();
    cfg.autostart_enabled = autostart_enabled;
    persist_config(&state, cfg)?;
    emit_state(&app);

    if let Some(win) = app.get_webview_window("main") {
        let _ = win.hide();
    }

    if state.config.lock().unwrap().notifications_enabled {
        let _ = app
            .notification()
            .builder()
            .title("Omega Pic Receive ist bereit")
            .body(format!(
                "Läuft neben der Uhr. Drücke {} für deinen nächsten Screenshot.",
                state.config.lock().unwrap().hotkey.display
            ))
            .show();
    }

    Ok(state.snapshot())
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
    save_dir: String,
    watch_window_secs: u64,
    notifications_enabled: bool,
    autostart_enabled: bool,
    auto_check_updates: bool,
) -> Result<AppStateSnapshot, String> {
    let verified_dir = ensure_writable_dir(&PathBuf::from(save_dir.trim()))?;
    sync_autostart(&app, autostart_enabled)?;

    let mut cfg = state.config.lock().unwrap().clone();
    cfg.save_dir = verified_dir.to_string_lossy().to_string();
    cfg.watch_window_secs = watch_window_secs;
    cfg.notifications_enabled = notifications_enabled;
    cfg.autostart_enabled = autostart_enabled;
    cfg.auto_check_updates = auto_check_updates;
    persist_config(&state, cfg)?;
    emit_state(&app);
    Ok(state.snapshot())
}

#[tauri::command]
fn reset_default_save_dir() -> String {
    default_save_dir().to_string_lossy().to_string()
}

#[tauri::command]
fn start_hotkey_recording(app: AppHandle, state: State<'_, Arc<AppRuntime>>) -> AppStateSnapshot {
    state.shared_hotkey.lock().unwrap().recording = true;
    emit_state(&app);
    state.snapshot()
}

#[tauri::command]
fn cancel_hotkey_recording(app: AppHandle, state: State<'_, Arc<AppRuntime>>) -> AppStateSnapshot {
    state.shared_hotkey.lock().unwrap().recording = false;
    emit_state(&app);
    state.snapshot()
}

#[tauri::command]
fn set_hotkey(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    key_code: u32,
) -> Result<AppStateSnapshot, String> {
    let new_hk = format_hotkey(ctrl, alt, shift, win, key_code)
        .ok_or_else(|| "Ungültige Taste. Bitte wähle eine normale Taste (ggf. mit Strg/Alt/Umschalt/Win).".to_string())?;
    state.shared_hotkey.lock().unwrap().recording = false;
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.hotkey = new_hk.clone();
    persist_config(&state, cfg)?;
    *state.last_error.lock().unwrap() = None;
    append_app_log(&format!("Hotkey updated via window: {}", new_hk.display));
    emit_state(&app);
    Ok(state.snapshot())
}

#[tauri::command]
fn reset_default_hotkey(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<AppStateSnapshot, String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.hotkey = HotkeyConfig::default();
    persist_config(&state, cfg)?;
    emit_state(&app);
    Ok(state.snapshot())
}

#[tauri::command]
fn toggle_pause(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<AppStateSnapshot, String> {
    let mut cfg = state.config.lock().unwrap().clone();
    cfg.listening_paused = !cfg.listening_paused;
    persist_config(&state, cfg)?;
    emit_state(&app);
    Ok(state.snapshot())
}

#[tauri::command]
fn open_save_folder(app: AppHandle, state: State<'_, Arc<AppRuntime>>) -> Result<(), String> {
    let dir = state.config.lock().unwrap().save_dir.clone();
    let verified = ensure_writable_dir(&PathBuf::from(&dir))?;
    app.opener()
        .open_path(verified.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| format!("Ordner konnte nicht geöffnet werden: {}", e))
}

#[tauri::command]
fn reset_corrupt_config(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<AppStateSnapshot, String> {
    let fresh = AppConfig::default();
    persist_config(&state, fresh)?;
    emit_state(&app);
    Ok(state.snapshot())
}

#[tauri::command]
async fn check_for_updates(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<UpdateInfo, String> {
    Ok(state.updater.check_for_updates(&app).await)
}

#[tauri::command]
async fn start_update_download(
    app: AppHandle,
    state: State<'_, Arc<AppRuntime>>,
) -> Result<UpdateInfo, String> {
    Ok(state.updater.start_download(&app).await)
}

#[tauri::command]
fn cancel_update_download(app: AppHandle, state: State<'_, Arc<AppRuntime>>) -> bool {
    state.updater.cancel_download(&app)
}

#[tauri::command]
fn install_update(app: AppHandle, state: State<'_, Arc<AppRuntime>>) -> Result<(), String> {
    state.updater.install_update(&app)
}

fn append_app_log(msg: &str) {
    if let Ok(cfg_path) = config_file_path() {
        if let Some(dir) = cfg_path.parent() {
            let log_path = dir.join("app.log");
            if let Ok(meta) = std::fs::metadata(&log_path) {
                if meta.len() > 131_072 {
                    let _ = std::fs::remove_file(&log_path);
                }
            }
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log_path)
            {
                use std::io::Write;
                let ts = chrono::Local::now().format("%Y-%m-%d %H:%M:%S%.3f");
                let _ = writeln!(f, "[{}] {}", ts, msg);
            }
        }
    }
}

enum ClipboardCaptureOutcome {
    Saved(PathBuf),
    NoImage,
    BusyOrError(String),
}

fn spawn_hotkey_and_watch_worker(
    app: AppHandle,
    runtime: Arc<AppRuntime>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<HotkeyEvent>,
) {
    tauri::async_runtime::spawn(async move {
        let mut active_session: Option<WatchSession> = None;
        let mut tick = tokio::time::interval(Duration::from_millis(80));

        loop {
            tokio::select! {
                Some(event) = rx.recv() => {
                    match event {
                        HotkeyEvent::HookReady => {
                            *runtime.hook_error.lock().unwrap() = None;
                            append_app_log("WH_KEYBOARD_LL hook installed");
                            emit_state(&app);
                        }
                        HotkeyEvent::HookError(err) => {
                            append_app_log(&format!("Hook error: {}", err));
                            *runtime.hook_error.lock().unwrap() = Some(err);
                            emit_state(&app);
                        }
                        HotkeyEvent::Recorded(new_hk) => {
                            let label = new_hk.display.clone();
                            let mut cfg = runtime.config.lock().unwrap().clone();
                            cfg.hotkey = new_hk;
                            if let Err(e) = persist_config(&runtime, cfg) {
                                *runtime.last_error.lock().unwrap() = Some(e);
                            } else {
                                *runtime.last_error.lock().unwrap() = None;
                                append_app_log(&format!("Hotkey updated via hook: {}", label));
                            }
                            emit_state(&app);
                        }
                        HotkeyEvent::RecordCancelled => {
                            emit_state(&app);
                        }
                        HotkeyEvent::Triggered { baseline_clipboard_seq } => {
                            let cfg = runtime.config.lock().unwrap().clone();
                            if !cfg.setup_completed || cfg.listening_paused {
                                continue;
                            }
                            let duration = Duration::from_secs(cfg.watch_window_secs);
                            append_app_log(&format!(
                                "Trigger detected: baseline_seq={}, window={}s",
                                baseline_clipboard_seq, cfg.watch_window_secs
                            ));
                            active_session = Some(WatchSession::new(
                                baseline_clipboard_seq,
                                duration,
                                std::time::Instant::now(),
                            ));
                            *runtime.watching_remaining_secs.lock().unwrap() = cfg.watch_window_secs;
                            *runtime.last_error.lock().unwrap() = None;
                            emit_state(&app);
                        }
                    }
                }
                _ = tick.tick() => {
                    let Some(session) = active_session.as_mut() else {
                        continue;
                    };

                    let now = std::time::Instant::now();
                    let current_seq = current_clipboard_sequence();
                    match session.evaluate(current_seq, now) {
                        PollDecision::Expired => {
                            if let Some(err) = session.last_clipboard_error.take() {
                                append_app_log(&format!("Watch expired with clipboard error: {}", err));
                                *runtime.last_error.lock().unwrap() = Some(err);
                            } else {
                                append_app_log("Watch expired without new clipboard image");
                            }
                            active_session = None;
                            *runtime.watching_remaining_secs.lock().unwrap() = 0;
                            emit_state(&app);
                        }
                        PollDecision::KeepWaiting => {
                            let elapsed = now.duration_since(session.started_at);
                            let rem = session.duration.saturating_sub(elapsed).as_secs().max(1);
                            let mut rem_guard = runtime.watching_remaining_secs.lock().unwrap();
                            if *rem_guard != rem {
                                *rem_guard = rem;
                                drop(rem_guard);
                                emit_state(&app);
                            }
                        }
                        PollDecision::SaveCandidate => {
                            let cfg = runtime.config.lock().unwrap().clone();
                            let save_dir = PathBuf::from(&cfg.save_dir);
                            let capture_res = tokio::task::spawn_blocking(move || {
                                match try_read_clipboard_image() {
                                    Ok(Some((w, h, bytes))) => {
                                        match save_rgba_as_png_atomic(&save_dir, w, h, bytes) {
                                            Ok(path) => ClipboardCaptureOutcome::Saved(path),
                                            Err(e) => ClipboardCaptureOutcome::BusyOrError(e),
                                        }
                                    }
                                    Ok(None) => ClipboardCaptureOutcome::NoImage,
                                    Err(e) => ClipboardCaptureOutcome::BusyOrError(e),
                                }
                            })
                            .await;

                            match capture_res {
                                Ok(ClipboardCaptureOutcome::Saved(saved_path)) => {
                                    let file_name = saved_path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().to_string())
                                        .unwrap_or_else(|| "Screenshot.png".to_string());
                                    append_app_log(&format!(
                                        "Saved screenshot: {} (seq={} -> {})",
                                        file_name, session.baseline_seq, current_seq
                                    ));
                                    let info = SavedShotInfo {
                                        file_name: file_name.clone(),
                                        full_path: saved_path.to_string_lossy().to_string(),
                                        saved_at: chrono::Local::now().format("%H:%M:%S").to_string(),
                                    };
                                    *runtime.last_saved.lock().unwrap() = Some(info);
                                    *runtime.last_error.lock().unwrap() = None;
                                    *runtime.saved_count.lock().unwrap() += 1;

                                    if cfg.notifications_enabled {
                                        let _ = app
                                            .notification()
                                            .builder()
                                            .title("Screenshot gespeichert")
                                            .body(format!("{} in {}", file_name, cfg.save_dir))
                                            .show();
                                    }
                                    active_session = None;
                                    *runtime.watching_remaining_secs.lock().unwrap() = 0;
                                    emit_state(&app);
                                }
                                Ok(ClipboardCaptureOutcome::NoImage) => {
                                    session.mark_non_image_seq(current_seq);
                                }
                                Ok(ClipboardCaptureOutcome::BusyOrError(err)) => {
                                    session.last_clipboard_error = Some(err);
                                }
                                Err(join_err) => {
                                    session.last_clipboard_error = Some(format!("Interner Speicherfehler: {}", join_err));
                                }
                            }
                        }
                    }
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let (loaded_cfg, config_error) = match config_file_path() {
        Ok(p) => match load_config_from_path(&p) {
            Ok(c) => (c, None),
            Err(e) => (AppConfig::default(), Some(e)),
        },
        Err(e) => (AppConfig::default(), Some(e)),
    };

    let shared_hotkey: SharedHotkeyState = Arc::new(Mutex::new(HotkeyRuntimeConfig {
        hotkey: loaded_cfg.hotkey.clone(),
        paused: loaded_cfg.listening_paused,
        recording: false,
    }));

    let app_version = env!("CARGO_PKG_VERSION").to_string();
    let runtime = Arc::new(AppRuntime {
        config: Mutex::new(loaded_cfg.clone()),
        config_error: Mutex::new(config_error.clone()),
        shared_hotkey: shared_hotkey.clone(),
        watching_remaining_secs: Mutex::new(0),
        last_saved: Mutex::new(None),
        last_error: Mutex::new(None),
        hook_error: Mutex::new(None),
        saved_count: Mutex::new(0),
        updater: Arc::new(UpdateManager::new(app_version)),
        pause_menu_item: Mutex::new(None),
    });

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .manage(runtime.clone())
        .invoke_handler(tauri::generate_handler![
            get_app_state,
            complete_setup,
            update_settings,
            reset_default_save_dir,
            start_hotkey_recording,
            cancel_hotkey_recording,
            set_hotkey,
            reset_default_hotkey,
            toggle_pause,
            open_save_folder,
            reset_corrupt_config,
            check_for_updates,
            start_update_download,
            cancel_update_download,
            install_update,
        ])
        .setup(move |app| {
            let open_item = MenuItem::with_id(app, "open", "Einstellungen öffnen", true, None::<&str>)?;
            let folder_item =
                MenuItem::with_id(app, "open_folder", "Zielordner öffnen", true, None::<&str>)?;
            let pause_label = if loaded_cfg.listening_paused {
                "Überwachung fortsetzen"
            } else {
                "Überwachung pausieren"
            };
            let pause_item = MenuItem::with_id(app, "toggle_pause", pause_label, true, None::<&str>)?;
            let update_item =
                MenuItem::with_id(app, "check_updates", "Nach Updates suchen", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Beenden", true, None::<&str>)?;

            *runtime.pause_menu_item.lock().unwrap() = Some(pause_item.clone());

            let menu = Menu::with_items(
                app,
                &[&open_item, &folder_item, &pause_item, &update_item, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id("main-tray")
                .tooltip("Omega Pic Receive")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show_main_window(app),
                    "open_folder" => {
                        let rt = app.state::<Arc<AppRuntime>>();
                        let dir = rt.config.lock().unwrap().save_dir.clone();
                        if let Ok(verified) = ensure_writable_dir(&PathBuf::from(&dir)) {
                            let _ = app
                                .opener()
                                .open_path(verified.to_string_lossy().to_string(), None::<&str>);
                        }
                    }
                    "toggle_pause" => {
                        let rt = app.state::<Arc<AppRuntime>>();
                        let mut cfg = rt.config.lock().unwrap().clone();
                        cfg.listening_paused = !cfg.listening_paused;
                        let _ = persist_config(&rt, cfg);
                        emit_state(app);
                    }
                    "check_updates" => {
                        show_main_window(app);
                        let handle = app.clone();
                        tauri::async_runtime::spawn(async move {
                            let rt = handle.state::<Arc<AppRuntime>>();
                            let _ = rt.updater.check_for_updates(&handle).await;
                        });
                    }
                    "quit" => {
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            tray_builder.build(app)?;

            let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
            start_keyboard_hook(shared_hotkey.clone(), move |ev| {
                let _ = tx.send(ev);
            });
            spawn_hotkey_and_watch_worker(app.handle().clone(), runtime.clone(), rx);

            // Show window on first-run setup or if config is corrupt; otherwise stay in tray
            let show_on_start = !loaded_cfg.setup_completed
                || config_error.is_some()
                || std::env::args().any(|a| a == "--show");
            if show_on_start {
                show_main_window(app.handle());
            }

            // Optional background update check shortly after launch
            if loaded_cfg.auto_check_updates {
                let handle = app.handle().clone();
                let rt_bg = runtime.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    let info = rt_bg.updater.check_for_updates(&handle).await;
                    if info.status == UpdateStatus::Available
                        && rt_bg.config.lock().unwrap().notifications_enabled
                    {
                        if let Some(ver) = info.latest_version {
                            let _ = handle
                                .notification()
                                .builder()
                                .title("Update verfügbar")
                                .body(format!(
                                    "Omega Pic Receive {} ist verfügbar. Klicke unten rechts auf das Symbol, um zu aktualisieren.",
                                    ver
                                ))
                                .show();
                        }
                    }
                });
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running Omega Pic Receive");
}
