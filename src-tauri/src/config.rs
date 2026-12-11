use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const APP_FOLDER_NAME: &str = "OmegaPicReceive";
pub const MIN_WATCH_SECS: u64 = 3;
pub const MAX_WATCH_SECS: u64 = 60;
pub const DEFAULT_WATCH_SECS: u64 = 15;
pub const VK_SNAPSHOT_CODE: u32 = 0x2C;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HotkeyConfig {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key_code: u32,
    pub display: String,
}

impl Default for HotkeyConfig {
    fn default() -> Self {
        Self {
            ctrl: false,
            alt: false,
            shift: false,
            win: false,
            key_code: VK_SNAPSHOT_CODE,
            display: "Druck (PrintScreen)".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub setup_completed: bool,
    pub save_dir: String,
    pub hotkey: HotkeyConfig,
    pub watch_window_secs: u64,
    pub notifications_enabled: bool,
    pub autostart_enabled: bool,
    pub listening_paused: bool,
    pub auto_check_updates: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            setup_completed: false,
            save_dir: default_save_dir().to_string_lossy().to_string(),
            hotkey: HotkeyConfig::default(),
            watch_window_secs: DEFAULT_WATCH_SECS,
            notifications_enabled: true,
            autostart_enabled: false,
            listening_paused: false,
            auto_check_updates: true,
        }
    }
}

impl AppConfig {
    pub fn normalized(mut self) -> Self {
        self.watch_window_secs = self.watch_window_secs.clamp(MIN_WATCH_SECS, MAX_WATCH_SECS);
        self.save_dir = strip_unc_prefix(self.save_dir.trim());
        if self.save_dir.is_empty() {
            self.save_dir = default_save_dir().to_string_lossy().to_string();
        }
        if self.hotkey.key_code == 0 {
            self.hotkey = HotkeyConfig::default();
        }
        self
    }
}

pub fn strip_unc_prefix(raw: &str) -> String {
    raw.strip_prefix(r"\\?\").unwrap_or(raw).to_string()
}

pub fn default_save_dir() -> PathBuf {
    let base = dirs::picture_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Pictures")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join(APP_FOLDER_NAME)
}

pub fn config_file_path() -> Result<PathBuf, String> {
    let base = dirs::config_dir()
        .or_else(dirs::data_local_dir)
        .ok_or_else(|| "Konfigurationsverzeichnis konnte nicht ermittelt werden.".to_string())?;
    Ok(base.join(APP_FOLDER_NAME).join("config.json"))
}

pub fn load_config_from_path(path: &Path) -> Result<AppConfig, String> {
    if !path.exists() {
        return Ok(AppConfig::default());
    }
    let raw = fs::read_to_string(path).map_err(|e| {
        format!(
            "Konfiguration konnte nicht gelesen werden ({}): {}",
            path.display(),
            e
        )
    })?;
    let parsed: AppConfig = serde_json::from_str(&raw).map_err(|e| {
        let backup_note = backup_corrupt_file(path)
            .map(|p| format!(" Sicherung erstellt unter: {}", p.display()))
            .unwrap_or_default();
        format!(
            "Konfigurationsdatei ist beschädigt ({}).{}",
            e, backup_note
        )
    })?;
    Ok(parsed.normalized())
}

fn backup_corrupt_file(path: &Path) -> Option<PathBuf> {
    let parent = path.parent()?;
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let backup = parent.join(format!("config.corrupt.{}.json", stamp));
    fs::copy(path, &backup).ok()?;
    Some(backup)
}

pub fn save_config_to_path(path: &Path, config: &AppConfig) -> Result<(), String> {
    let clean = config.clone().normalized();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| format!("Konfigurationsordner konnte nicht erstellt werden: {}", e))?;
    }

    let json = serde_json::to_string_pretty(&clean)
        .map_err(|e| format!("Konfiguration konnte nicht serialisiert werden: {}", e))?;

    let parent = path
        .parent()
        .ok_or_else(|| "Ungültiger Konfigurationspfad.".to_string())?;
    let tmp_path = parent.join(format!(".config.{}.tmp", Uuid::new_v4()));

    {
        let mut file = fs::File::create(&tmp_path)
            .map_err(|e| format!("Temporäre Konfiguration konnte nicht erstellt werden: {}", e))?;
        file.write_all(json.as_bytes())
            .map_err(|e| format!("Konfiguration konnte nicht geschrieben werden: {}", e))?;
        file.sync_all()
            .map_err(|e| format!("Konfiguration konnte nicht synchronisiert werden: {}", e))?;
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Konfiguration konnte nicht gespeichert werden: {}", err));
    }

    Ok(())
}

/// Ensures the target screenshot folder exists and is writable.
pub fn ensure_writable_dir(dir: &Path) -> Result<PathBuf, String> {
    let trimmed = dir.to_string_lossy().trim().to_string();
    if trimmed.is_empty() {
        return Err("Der Zielordner darf nicht leer sein.".to_string());
    }
    let target = PathBuf::from(trimmed);
    fs::create_dir_all(&target)
        .map_err(|e| format!("Zielordner konnte nicht erstellt werden: {}", e))?;

    let probe = target.join(format!(".omega_probe_{}.tmp", Uuid::new_v4()));
    {
        let mut file = fs::File::create(&probe)
            .map_err(|e| format!("Keine Schreibrechte im Zielordner ({}): {}", target.display(), e))?;
        file.write_all(b"ok")
            .map_err(|e| format!("Schreibtest im Zielordner fehlgeschlagen: {}", e))?;
    }
    let _ = fs::remove_file(&probe);

    let canon = fs::canonicalize(&target).unwrap_or(target);
    Ok(PathBuf::from(strip_unc_prefix(&canon.to_string_lossy())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("omega_pic_receive_{}_{}", name, Uuid::new_v4()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn default_config_uses_pictures_subfolder_and_printscreen() {
        let cfg = AppConfig::default();
        assert!(!cfg.setup_completed);
        assert!(cfg.save_dir.ends_with("OmegaPicReceive"));
        assert_eq!(cfg.hotkey.key_code, VK_SNAPSHOT_CODE);
        assert_eq!(cfg.watch_window_secs, 15);
        assert!(!cfg.autostart_enabled);
    }

    #[test]
    fn save_and_load_roundtrip_and_clamp() {
        let dir = temp_dir("roundtrip");
        let cfg_path = dir.join("config.json");
        let mut cfg = AppConfig::default();
        cfg.setup_completed = true;
        cfg.watch_window_secs = 999;
        cfg.hotkey = HotkeyConfig {
            ctrl: true,
            alt: false,
            shift: true,
            win: false,
            key_code: 0x53,
            display: "Strg + Umschalt + S".to_string(),
        };

        save_config_to_path(&cfg_path, &cfg).unwrap();
        let loaded = load_config_from_path(&cfg_path).unwrap();
        assert!(loaded.setup_completed);
        assert_eq!(loaded.watch_window_secs, MAX_WATCH_SECS);
        assert_eq!(loaded.hotkey.key_code, 0x53);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_errors_and_creates_backup() {
        let dir = temp_dir("corrupt");
        let cfg_path = dir.join("config.json");
        fs::write(&cfg_path, "{ invalid json !!!").unwrap();

        let res = load_config_from_path(&cfg_path);
        assert!(res.is_err());

        let backups: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with("config.corrupt."))
            .collect();
        assert_eq!(backups.len(), 1);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_writable_dir_creates_and_verifies() {
        let base = temp_dir("writable");
        let nested = base.join("Sub").join("Shots");
        let verified = ensure_writable_dir(&nested).unwrap();
        assert!(verified.exists());
        let _ = fs::remove_dir_all(&base);
    }
}
