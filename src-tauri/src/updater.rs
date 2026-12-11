use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;

pub const RELEASES_API_URL: &str =
    "https://api.github.com/repos/OmegaProjct/Omega-Pic-Receive/releases/latest";
pub const RELEASES_WEB_URL: &str =
    "https://github.com/OmegaProjct/Omega-Pic-Receive/releases";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available,
    NotPublished,
    Downloading,
    Downloaded,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub status: UpdateStatus,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub release_name: Option<String>,
    pub release_notes: Option<String>,
    pub release_url: String,
    pub download_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub computed_sha256: Option<String>,
    pub checksum_verified: bool,
    pub download_percent: u8,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub error: Option<String>,
}

impl UpdateInfo {
    pub fn idle(current_version: String) -> Self {
        Self {
            status: UpdateStatus::Idle,
            current_version,
            latest_version: None,
            release_name: None,
            release_notes: None,
            release_url: RELEASES_WEB_URL.to_string(),
            download_url: None,
            expected_sha256: None,
            computed_sha256: None,
            checksum_verified: false,
            download_percent: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            error: None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
    digest: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: Option<String>,
    name: Option<String>,
    body: Option<String>,
    html_url: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    if current.trim().is_empty() || latest.trim().is_empty() {
        return false;
    }
    let parse = |v: &str| -> (u64, u64, u64) {
        let clean = v.trim().trim_start_matches(['v', 'V']);
        let base = clean.split('-').next().unwrap_or("");
        let mut parts = base.split('.').map(|p| p.parse::<u64>().unwrap_or(0));
        (
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
            parts.next().unwrap_or(0),
        )
    };
    parse(latest) > parse(current)
}

fn is_hex_sha256(token: &str) -> bool {
    token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit())
}

fn extract_first_sha256_token(line: &str) -> Option<String> {
    for raw in line.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | '<' | '>' | ',' | ';')) {
        let trimmed = raw.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if is_hex_sha256(trimmed) {
            return Some(trimmed.to_lowercase());
        }
    }
    None
}

fn line_matches_asset(line: &str, asset_name: &str) -> bool {
    let mut start = 0usize;
    while let Some(pos) = line[start..].find(asset_name) {
        let abs_start = start + pos;
        let abs_end = abs_start + asset_name.len();
        let left_ok = abs_start == 0
            || matches!(
                line.as_bytes()[abs_start - 1] as char,
                ' ' | '\t' | '"' | '\'' | '`' | '(' | '[' | '{' | '<' | '|' | '*' | ',' | ';' | ':' | '/' | '\\'
            );
        let right_ok = abs_end == line.len()
            || matches!(
                line.as_bytes()[abs_end] as char,
                ' ' | '\t' | '\r' | '\n' | '"' | '\'' | '`' | ')' | ']' | '}' | '>' | '|' | '*' | ',' | ';' | ':' | '='
            );
        if left_ok && right_ok {
            return true;
        }
        start = abs_start + 1;
    }
    false
}

pub fn parse_sha256_from_text(text: &str, asset_name: Option<&str>) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }

    if let Some(target) = asset_name {
        for line in text.lines() {
            if line_matches_asset(line, target) {
                if let Some(hash) = extract_first_sha256_token(line) {
                    return Some(hash);
                }
            }
        }
        return None;
    }

    for line in text.lines() {
        let lower = line.to_lowercase();
        if lower.contains("sha256") || lower.contains("sha-256") {
            if let Some(hash) = extract_first_sha256_token(line) {
                return Some(hash);
            }
        }
    }

    extract_first_sha256_token(text)
}

pub fn validate_asset_checksum(computed: &str, expected: &str) -> bool {
    let c = computed.trim();
    let e = expected.trim();
    !c.is_empty() && !e.is_empty() && c.eq_ignore_ascii_case(e)
}

pub struct UpdateManager {
    info: Arc<Mutex<UpdateInfo>>,
    download_generation: Arc<AtomicU64>,
    installing: Arc<AtomicBool>,
    downloaded_file: Arc<Mutex<Option<PathBuf>>>,
}

impl UpdateManager {
    pub fn new(current_version: String) -> Self {
        Self {
            info: Arc::new(Mutex::new(UpdateInfo::idle(current_version))),
            download_generation: Arc::new(AtomicU64::new(0)),
            installing: Arc::new(AtomicBool::new(false)),
            downloaded_file: Arc::new(Mutex::new(None)),
        }
    }

    pub fn get_info(&self) -> UpdateInfo {
        self.info.lock().unwrap().clone()
    }

    fn emit(&self, app: &AppHandle) {
        let snapshot = self.get_info();
        let _ = app.emit("update-state-changed", snapshot);
    }

    pub async fn check_for_updates(&self, app: &AppHandle) -> UpdateInfo {
        {
            let guard = self.info.lock().unwrap();
            if matches!(
                guard.status,
                UpdateStatus::Downloading | UpdateStatus::Downloaded
            ) {
                return guard.clone();
            }
        }

        let current_version = self.info.lock().unwrap().current_version.clone();
        {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Checking;
            guard.error = None;
        }
        self.emit(app);

        let client = match reqwest::Client::builder()
            .user_agent("Omega-Pic-Receive-App")
            .timeout(std::time::Duration::from_secs(15))
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                let mut guard = self.info.lock().unwrap();
                guard.status = UpdateStatus::Error;
                guard.error = Some(format!("HTTP-Client-Fehler: {}", e));
                let res = guard.clone();
                drop(guard);
                self.emit(app);
                return res;
            }
        };

        let resp = match client
            .get(RELEASES_API_URL)
            .header("Accept", "application/vnd.github.v3+json")
            .header("Cache-Control", "no-cache")
            .send()
            .await
        {
            Ok(r) => r,
            Err(e) => {
                let mut guard = self.info.lock().unwrap();
                guard.status = UpdateStatus::Error;
                guard.error = Some(format!("Update-Prüfung fehlgeschlagen: {}", e));
                let res = guard.clone();
                drop(guard);
                self.emit(app);
                return res;
            }
        };

        if resp.status().as_u16() == 404 {
            let mut guard = self.info.lock().unwrap();
            *guard = UpdateInfo {
                status: UpdateStatus::NotPublished,
                current_version: current_version.clone(),
                latest_version: Some(current_version),
                release_name: None,
                release_notes: Some(
                    "Bislang wurden noch keine öffentlichen Releases auf GitHub veröffentlicht."
                        .to_string(),
                ),
                release_url: RELEASES_WEB_URL.to_string(),
                download_url: None,
                expected_sha256: None,
                computed_sha256: None,
                checksum_verified: false,
                download_percent: 0,
                downloaded_bytes: 0,
                total_bytes: 0,
                error: None,
            };
            let res = guard.clone();
            drop(guard);
            self.emit(app);
            return res;
        }

        if !resp.status().is_success() {
            let status = resp.status();
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Error;
            guard.error = Some(format!("GitHub API meldet Status {}", status));
            let res = guard.clone();
            drop(guard);
            self.emit(app);
            return res;
        }

        let release: GithubRelease = match resp.json().await {
            Ok(r) => r,
            Err(e) => {
                let mut guard = self.info.lock().unwrap();
                guard.status = UpdateStatus::Error;
                guard.error = Some(format!("Antwort konnte nicht gelesen werden: {}", e));
                let res = guard.clone();
                drop(guard);
                self.emit(app);
                return res;
            }
        };

        let raw_tag = release
            .tag_name
            .clone()
            .or_else(|| release.name.clone())
            .unwrap_or_default();
        let latest_version = raw_tag.trim_start_matches(['v', 'V']).to_string();
        let update_available = is_newer_version(&current_version, &latest_version);

        // Select Windows installer .exe (prefer non-portable NSIS setup)
        let target_asset = release
            .assets
            .iter()
            .find(|a| {
                a.name.to_lowercase().ends_with(".exe")
                    && !a.name.to_lowercase().contains("portable")
            })
            .or_else(|| {
                release
                    .assets
                    .iter()
                    .find(|a| a.name.to_lowercase().ends_with(".exe"))
            });

        let mut download_url: Option<String> = None;
        let mut expected_sha256: Option<String> = None;

        if let Some(asset) = target_asset {
            if asset.browser_download_url.starts_with("https://") {
                download_url = Some(asset.browser_download_url.clone());
            }

            if let Some(digest) = &asset.digest {
                if let Some(hex_part) = digest.strip_prefix("sha256:") {
                    if is_hex_sha256(hex_part) {
                        expected_sha256 = Some(hex_part.to_lowercase());
                    }
                }
            }

            if expected_sha256.is_none() {
                let target_lower = asset.name.to_lowercase();
                for cand in &release.assets {
                    let cname = cand.name.to_lowercase();
                    let looks_like_sums = cname.ends_with(".sha256")
                        || cname.ends_with(".sha256sum")
                        || cname.contains("sha256")
                        || cname.ends_with(".sums")
                        || cname.contains("checksum");
                    if !looks_like_sums || !cand.browser_download_url.starts_with("https://") {
                        continue;
                    }
                    let is_target_sidecar = cname == format!("{}.sha256", target_lower)
                        || cname == format!("{}.sha256sum", target_lower);
                    if let Ok(sum_resp) = client.get(&cand.browser_download_url).send().await {
                        if sum_resp.status().is_success() {
                            if let Ok(sum_text) = sum_resp.text().await {
                                if let Some(parsed) =
                                    parse_sha256_from_text(&sum_text, Some(&asset.name))
                                {
                                    expected_sha256 = Some(parsed);
                                    break;
                                } else if is_target_sidecar {
                                    let trimmed = sum_text.trim();
                                    if is_hex_sha256(trimmed) {
                                        expected_sha256 = Some(trimmed.to_lowercase());
                                        break;
                                    }
                                }
                            }
                        }
                    }
                }
            }

            if expected_sha256.is_none() {
                if let Some(body) = &release.body {
                    expected_sha256 = parse_sha256_from_text(body, Some(&asset.name));
                }
            }
        }

        let mut guard = self.info.lock().unwrap();
        *guard = UpdateInfo {
            status: if update_available {
                UpdateStatus::Available
            } else {
                UpdateStatus::UpToDate
            },
            current_version,
            latest_version: Some(latest_version),
            release_name: release.name.or(Some(raw_tag)),
            release_notes: release
                .body
                .or_else(|| Some("Keine Versionshinweise verfügbar.".to_string())),
            release_url: release
                .html_url
                .unwrap_or_else(|| RELEASES_WEB_URL.to_string()),
            download_url,
            expected_sha256,
            computed_sha256: None,
            checksum_verified: false,
            download_percent: 0,
            downloaded_bytes: 0,
            total_bytes: 0,
            error: None,
        };
        let res = guard.clone();
        drop(guard);
        self.emit(app);
        res
    }

    pub async fn start_download(&self, app: &AppHandle) -> UpdateInfo {
        let (download_url, expected_sha256) = {
            let guard = self.info.lock().unwrap();
            if matches!(
                guard.status,
                UpdateStatus::Downloading | UpdateStatus::Downloaded
            ) {
                return guard.clone();
            }
            (guard.download_url.clone(), guard.expected_sha256.clone())
        };

        let Some(url) = download_url.filter(|u| u.starts_with("https://")) else {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Error;
            guard.error =
                Some("Kein gültiger HTTPS-Download-Link für das Installationspaket gefunden."
                    .to_string());
            let res = guard.clone();
            drop(guard);
            self.emit(app);
            return res;
        };

        let Some(expected_hash) = expected_sha256 else {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Error;
            guard.error = Some(
                "Update blockiert: Für dieses Release liegt keine SHA-256-Prüfsumme vor."
                    .to_string(),
            );
            let res = guard.clone();
            drop(guard);
            self.emit(app);
            return res;
        };

        let generation = self.download_generation.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Downloading;
            guard.download_percent = 0;
            guard.downloaded_bytes = 0;
            guard.total_bytes = 0;
            guard.error = None;
        }
        self.emit(app);

        let update_dir = std::env::temp_dir().join("omega-pic-receive-updates");
        if let Err(e) = fs::create_dir_all(&update_dir) {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Error;
            guard.error = Some(format!("Download-Ordner konnte nicht erstellt werden: {}", e));
            let res = guard.clone();
            drop(guard);
            self.emit(app);
            return res;
        }

        let dest_path = update_dir.join(format!("Omega-Pic-Receive-Update-{}.exe", Uuid::new_v4()));
        *self.downloaded_file.lock().unwrap() = Some(dest_path.clone());

        let result = self
            .stream_download_and_hash(app, &url, &dest_path, generation)
            .await;

        match result {
            Ok(computed_hash) => {
                if self.download_generation.load(Ordering::SeqCst) != generation {
                    let _ = fs::remove_file(&dest_path);
                    return self.get_info();
                }

                if !validate_asset_checksum(&computed_hash, &expected_hash) {
                    let _ = fs::remove_file(&dest_path);
                    *self.downloaded_file.lock().unwrap() = None;
                    let mut guard = self.info.lock().unwrap();
                    guard.status = UpdateStatus::Error;
                    guard.download_percent = 0;
                    guard.error = Some(
                        "Integritätsprüfung fehlgeschlagen: Die SHA-256-Prüfsumme stimmt nicht überein."
                            .to_string(),
                    );
                    let res = guard.clone();
                    drop(guard);
                    self.emit(app);
                    return res;
                }

                let mut guard = self.info.lock().unwrap();
                guard.status = UpdateStatus::Downloaded;
                guard.download_percent = 100;
                guard.computed_sha256 = Some(computed_hash);
                guard.checksum_verified = true;
                guard.error = None;
                let res = guard.clone();
                drop(guard);
                self.emit(app);
                res
            }
            Err(err) => {
                let _ = fs::remove_file(&dest_path);
                if self.download_generation.load(Ordering::SeqCst) != generation {
                    return self.get_info();
                }
                *self.downloaded_file.lock().unwrap() = None;
                let mut guard = self.info.lock().unwrap();
                if err == "DOWNLOAD_CANCELLED" {
                    guard.status = UpdateStatus::Available;
                    guard.download_percent = 0;
                    guard.error = None;
                } else {
                    guard.status = UpdateStatus::Error;
                    guard.download_percent = 0;
                    guard.error = Some(err);
                }
                let res = guard.clone();
                drop(guard);
                self.emit(app);
                res
            }
        }
    }

    async fn stream_download_and_hash(
        &self,
        app: &AppHandle,
        url: &str,
        dest_path: &PathBuf,
        generation: u64,
    ) -> Result<String, String> {
        let client = reqwest::Client::builder()
            .user_agent("Omega-Pic-Receive-App")
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .map_err(|e| format!("HTTP-Client-Fehler: {}", e))?;

        let resp = client
            .get(url)
            .header("Accept", "application/octet-stream")
            .send()
            .await
            .map_err(|e| format!("Download fehlgeschlagen: {}", e))?;

        if !resp.url().scheme().eq_ignore_ascii_case("https") {
            return Err("Update-Downloads benötigen HTTPS.".to_string());
        }
        if !resp.status().is_success() {
            return Err(format!("Server meldet HTTP {}", resp.status()));
        }

        let total_bytes = resp.content_length().unwrap_or(0);
        let mut file = fs::File::create(dest_path)
            .map_err(|e| format!("Zieldatei konnte nicht erstellt werden: {}", e))?;
        let mut hasher = Sha256::new();
        let mut downloaded: u64 = 0;
        let mut last_emit = Instant::now();

        let mut stream = resp.bytes_stream();
        while let Some(chunk_res) = stream.next().await {
            if self.download_generation.load(Ordering::SeqCst) != generation {
                return Err("DOWNLOAD_CANCELLED".to_string());
            }
            let chunk = chunk_res.map_err(|e| format!("Übertragungsfehler: {}", e))?;
            file.write_all(&chunk)
                .map_err(|e| format!("Schreibfehler: {}", e))?;
            hasher.update(&chunk);
            downloaded += chunk.len() as u64;

            if last_emit.elapsed().as_millis() >= 100 || (total_bytes > 0 && downloaded == total_bytes)
            {
                last_emit = Instant::now();
                let percent = if total_bytes > 0 {
                    ((downloaded * 100) / total_bytes).min(100) as u8
                } else {
                    0
                };
                {
                    let mut guard = self.info.lock().unwrap();
                    guard.status = UpdateStatus::Downloading;
                    guard.downloaded_bytes = downloaded;
                    guard.total_bytes = total_bytes;
                    guard.download_percent = percent;
                }
                self.emit(app);
            }
        }

        file.sync_all()
            .map_err(|e| format!("Datei konnte nicht synchronisiert werden: {}", e))?;
        Ok(hex::encode(hasher.finalize()))
    }

    pub fn cancel_download(&self, app: &AppHandle) -> bool {
        let is_downloading = self.info.lock().unwrap().status == UpdateStatus::Downloading;
        if !is_downloading {
            return false;
        }
        self.download_generation.fetch_add(1, Ordering::SeqCst);
        if let Some(path) = self.downloaded_file.lock().unwrap().take() {
            let _ = fs::remove_file(path);
        }
        {
            let mut guard = self.info.lock().unwrap();
            guard.status = UpdateStatus::Available;
            guard.download_percent = 0;
            guard.downloaded_bytes = 0;
            guard.error = None;
        }
        self.emit(app);
        true
    }

    pub fn install_update(&self, app: &AppHandle) -> Result<(), String> {
        if self.installing.swap(true, Ordering::SeqCst) {
            return Err("Die Installation wurde bereits gestartet.".to_string());
        }

        let info = self.get_info();
        let file_path = self.downloaded_file.lock().unwrap().clone();
        let Some(installer_path) = file_path else {
            self.installing.store(false, Ordering::SeqCst);
            return Err("Kein heruntergeladenes Installationspaket gefunden.".to_string());
        };

        if info.status != UpdateStatus::Downloaded
            || !info.checksum_verified
            || !installer_path.exists()
        {
            self.installing.store(false, Ordering::SeqCst);
            return Err("Das Installationspaket wurde noch nicht verifiziert.".to_string());
        }

        if let Err(e) = std::process::Command::new(&installer_path).spawn() {
            self.installing.store(false, Ordering::SeqCst);
            return Err(format!("Installer konnte nicht gestartet werden: {}", e));
        }

        let app_clone = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            app_clone.exit(0);
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix() {
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(!is_newer_version("0.2.0", "0.2.0"));
        assert!(!is_newer_version("1.0.0", "0.9.9"));
    }

    #[test]
    fn sha256_parser_associates_exact_asset_name() {
        let sum = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa  Omega-Pic-Receive_0.2.0_x64-setup.exe\nbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb  other.exe\n";
        assert_eq!(
            parse_sha256_from_text(sum, Some("Omega-Pic-Receive_0.2.0_x64-setup.exe")),
            Some("a".repeat(64))
        );
        assert_eq!(parse_sha256_from_text(sum, Some("missing.exe")), None);
    }

    #[test]
    fn checksum_validation_fails_closed_on_mismatch_or_empty() {
        let h = "a".repeat(64);
        assert!(validate_asset_checksum(&h.to_uppercase(), &h));
        assert!(!validate_asset_checksum(&h, &"b".repeat(64)));
        assert!(!validate_asset_checksum("", &h));
        assert!(!validate_asset_checksum(&h, ""));
    }
}
