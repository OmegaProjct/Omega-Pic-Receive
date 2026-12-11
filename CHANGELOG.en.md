# Changelog

All notable changes to **Omega Pic Receive** are documented in this file.

## [0.1.1] - 2026-12-11

#### Fixed
- **Reliable Back-to-Back Screenshot Capture**: Removed the post-trigger clipboard image hash race condition that could discard fast or visually identical follow-up screenshots; capture now relies strictly on the pre-trigger Windows clipboard sequence number.
- **Faster Multi-Monitor Saving**: Moved PNG encoding off the async watcher loop and switched to fast lossless compression so high-resolution multi-monitor captures (e.g. 5760x2160) save quickly without blocking.
- **Visible Clipboard Error Reporting**: Surface persistent clipboard read errors after watch-window expiration instead of failing silently.

## [0.1.0] - 2026-12-11

#### Added
- **First-Run Setup**: Guided folder selection on first launch defaulting to `<User Pictures>\OmegaPicReceive` with optional Windows autostart toggle.
- **PrintScreen & Custom Shortcuts**: Non-blocking listener for Windows `PrintScreen` plus in-app key recorder for custom single keys or combinations.
- **Timed Clipboard Capture & Lossless PNG Saving**: Configurable watch window (default 15 seconds) that detects only newly copied clipboard images and saves them atomically with timestamps.
- **System Tray & Notifications**: Quiet background operation near the system clock with quick actions (Settings, Open Folder, Pause/Resume, Updates, Quit) and Windows toast notifications.
- **In-App Updater**: Checks public GitHub Releases with progress reporting and mandatory SHA-256 checksum verification before launching the installer.
