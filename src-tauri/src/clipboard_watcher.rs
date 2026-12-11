use image::codecs::png::{CompressionType, FilterType, PngEncoder};
use image::{ImageEncoder, RgbaImage};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct WatchSession {
    pub baseline_seq: u32,
    pub started_at: Instant,
    pub duration: Duration,
    pub last_seen_seq: u32,
    pub last_clipboard_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PollDecision {
    KeepWaiting,
    SaveCandidate,
    Expired,
}

impl WatchSession {
    pub fn new(baseline_seq: u32, duration: Duration, now: Instant) -> Self {
        Self {
            baseline_seq,
            started_at: now,
            duration,
            last_seen_seq: baseline_seq,
            last_clipboard_error: None,
        }
    }

    pub fn evaluate(&mut self, current_seq: u32, now: Instant) -> PollDecision {
        if now.duration_since(self.started_at) >= self.duration {
            return PollDecision::Expired;
        }
        if current_seq != self.last_seen_seq && current_seq != self.baseline_seq {
            return PollDecision::SaveCandidate;
        }
        PollDecision::KeepWaiting
    }

    pub fn mark_non_image_seq(&mut self, seq: u32) {
        self.last_seen_seq = seq;
    }
}

pub fn next_unique_filename(save_dir: &Path, now: chrono::DateTime<chrono::Local>) -> PathBuf {
    let base_stem = format!("OmegaPicReceive_{}", now.format("%Y-%m-%d_%H-%M-%S"));
    let first = save_dir.join(format!("{}.png", base_stem));
    if !first.exists() {
        return first;
    }
    for idx in 1..=999 {
        let candidate = save_dir.join(format!("{}_{:02}.png", base_stem, idx));
        if !candidate.exists() {
            return candidate;
        }
    }
    save_dir.join(format!("{}_{}.png", base_stem, Uuid::new_v4()))
}

pub fn save_rgba_as_png_atomic(
    save_dir: &Path,
    width: u32,
    height: u32,
    rgba_bytes: Vec<u8>,
) -> Result<PathBuf, String> {
    if width == 0 || height == 0 {
        return Err("Bild in der Zwischenablage ist leer.".to_string());
    }
    fs::create_dir_all(save_dir)
        .map_err(|e| format!("Zielordner konnte nicht erstellt werden: {}", e))?;

    let img = RgbaImage::from_raw(width, height, rgba_bytes)
        .ok_or_else(|| "Ungültige Bilddaten in der Zwischenablage.".to_string())?;

    let mut png_buffer: Vec<u8> = Vec::new();
    // Fast lossless compression keeps multi-monitor (e.g. 5760x2160) saves sub-second.
    let encoder =
        PngEncoder::new_with_quality(&mut png_buffer, CompressionType::Fast, FilterType::Sub);
    encoder
        .write_image(img.as_raw(), width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("PNG-Kodierung fehlgeschlagen: {}", e))?;

    let target_path = next_unique_filename(save_dir, chrono::Local::now());
    let tmp_path = save_dir.join(format!(".OmegaPicReceive_{}.tmp", Uuid::new_v4()));

    {
        let mut file = fs::File::create(&tmp_path)
            .map_err(|e| format!("Zieldatei konnte nicht angelegt werden: {}", e))?;
        file.write_all(&png_buffer)
            .map_err(|e| format!("Bilddaten konnten nicht geschrieben werden: {}", e))?;
        file.sync_all()
            .map_err(|e| format!("Datei konnte nicht auf Datenträger geschrieben werden: {}", e))?;
    }

    if let Err(err) = fs::rename(&tmp_path, &target_path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("Screenshot konnte nicht gespeichert werden: {}", err));
    }

    Ok(target_path)
}

#[cfg(windows)]
pub fn current_clipboard_sequence() -> u32 {
    unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() }
}

#[cfg(not(windows))]
pub fn current_clipboard_sequence() -> u32 {
    0
}

pub fn try_read_clipboard_image() -> Result<Option<(u32, u32, Vec<u8>)>, String> {
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| format!("Zwischenablage aktuell nicht erreichbar: {}", e))?;
    match clipboard.get_image() {
        Ok(img) => Ok(Some((
            img.width as u32,
            img.height as u32,
            img.bytes.into_owned(),
        ))),
        Err(arboard::Error::ContentNotAvailable) => Ok(None),
        Err(e) => Err(format!("Zwischenablage konnte nicht gelesen werden: {}", e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("omega_clip_test_{}_{}", name, Uuid::new_v4()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn watch_session_ignores_baseline_and_expires() {
        let t0 = Instant::now();
        let mut session = WatchSession::new(42, Duration::from_secs(15), t0);

        assert_eq!(
            session.evaluate(42, t0 + Duration::from_secs(1)),
            PollDecision::KeepWaiting
        );
        assert_eq!(
            session.evaluate(43, t0 + Duration::from_secs(2)),
            PollDecision::SaveCandidate
        );
        assert_eq!(
            session.evaluate(42, t0 + Duration::from_secs(15)),
            PollDecision::Expired
        );
    }

    #[test]
    fn watch_session_skips_non_image_seq_and_waits_for_next() {
        let t0 = Instant::now();
        let mut session = WatchSession::new(10, Duration::from_secs(15), t0);
        assert_eq!(
            session.evaluate(11, t0 + Duration::from_millis(100)),
            PollDecision::SaveCandidate
        );
        session.mark_non_image_seq(11);
        assert_eq!(
            session.evaluate(11, t0 + Duration::from_millis(200)),
            PollDecision::KeepWaiting
        );
        assert_eq!(
            session.evaluate(12, t0 + Duration::from_millis(300)),
            PollDecision::SaveCandidate
        );
    }

    #[test]
    fn atomic_png_save_writes_valid_png_and_handles_collisions() {
        let dir = temp_dir("png");
        let rgba = vec![
            0u8, 212u8, 255u8, 255u8, 255u8, 0u8, 128u8, 255u8, 10u8, 20u8, 30u8, 255u8, 40u8,
            50u8, 60u8, 255u8,
        ];
        let p1 = save_rgba_as_png_atomic(&dir, 2, 2, rgba.clone()).unwrap();
        let p2 = save_rgba_as_png_atomic(&dir, 2, 2, rgba).unwrap();

        assert!(p1.exists());
        assert!(p2.exists());
        assert_ne!(p1, p2);

        let decoded = image::open(&p1).unwrap();
        assert_eq!(decoded.width(), 2);
        assert_eq!(decoded.height(), 2);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn multimonitor_5760x2160_png_save_is_fast_and_valid() {
        let dir = temp_dir("5760x2160");
        let rgba = vec![42u8; 5760 * 2160 * 4];
        let start = Instant::now();
        let saved = save_rgba_as_png_atomic(&dir, 5760, 2160, rgba).unwrap();
        let elapsed = start.elapsed();
        assert!(saved.exists());
        assert!(elapsed < Duration::from_secs(5), "took {:?}", elapsed);
        let _ = fs::remove_dir_all(&dir);
    }
}
