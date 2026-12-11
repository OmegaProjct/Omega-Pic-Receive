# Entwicklertagebuch: Omega Pic Receive

## 2026-12-11 — GitHub-Veröffentlichung `v0.1.0` (Phase 5)

- **Was wurde geändert:**
  - Release-Workflow (`.github/workflows/release.yml`) für PowerShell-Asset-Übergabe und leerzeichenfreien Setup-Dateinamen (`Omega-Pic-Receive-0.1.0-x64-setup.exe`) gehärtet und `src-tauri/gen/` aus der Versionierung ausgeschlossen.
  - Öffentliches GitHub-Repository `OmegaProjct/Omega-Pic-Receive` erstellt, Initial-Stand auf `main` gepusht und Tag `v0.1.0` veröffentlicht.
- **Ausgeführte Prüfungen & Ergebnisse:**
  - Davids Desktop-Praxistest bestätigt Funktion am entsperrten Bildschirm.
  - GitHub-Actions-Workflow `CI` (`48830805634`) und `Release` (`48830830026`) auf `windows-latest` erfolgreich abgeschlossen (`success`).
  - `releases/latest`-API liefert `v0.1.0`, Setup-Installer (`3.835.028` Bytes, SHA-256-Digest) und `SHA256SUMS-0.1.0.txt`.
- **Offene Punkte & Risiken:**
  - Echter Download-/Installationsdurchlauf des In-App-Updaters wird erstmals beim nächsten Update (`> 0.1.0`) praktisch ausgelöst.
  - Live-Schaltung des vorbereiteten Eintrags auf `omegaprojects.de` wartet noch auf Freigabe.

## 2026-12-11 — Initiale Umsetzung (Phase 1 bis Phase 4)

- **Was wurde geändert:**
  - Neues Rust/Tauri-v2-Projekt unter `c:\Users\Dave1\Coding\Omega Pic Recieve` aufgebaut (`config.rs`, `hotkey.rs`, `clipboard_watcher.rs`, `updater.rs`, `lib.rs` sowie Vite/TypeScript-Frontend in `src/`).
  - Bereitgestelltes Logo in transparente runde App-/Tray-Icons (`.ico`, `.png`) überführt und in die Oberfläche sowie den NSIS-Installer eingebunden.
  - Erststart-Einrichtung mit vorbelegtem Zielordner `<User-Bilder>\OmegaPicReceive`, optionalem Autostart, passivem `WH_KEYBOARD_LL`-Tasten-Hook, Zeitfenster-Überwachung (3–60 s, Standard 15 s) und atomarer PNG-Speicherung umgesetzt.
  - In-App-Updater nach Omega-Orbit-Vorbild mit GitHub-Releases-Abfrage, 404-Handhabung, Streaming-Download und verpflichtender SHA-256-Prüfsummenkontrolle implementiert.
  - Open-Source-Dokumentation (`LICENSE`, `README.md` DE/EN, `CHANGELOG.md`, `CHANGELOG.en.md`), GitHub-Workflows (`ci.yml`, `release.yml`) und Screenshots (`setup.png`, `settings.png`, `updates.png`) erstellt.
  - Vorbereitung für die Omega Projects Homepage (`C:\Users\Dave1\Coding\Omega Projects Website\Neu`) inklusive Assets und Skript angelegt.

- **Ausgeführte Prüfungen & Ergebnisse:**
  - `npm run build` (`tsc && vite build`): bestanden (0 Fehler).
  - `cargo test --manifest-path src-tauri/Cargo.toml`: 13/13 Unit-Tests bestanden (Config-Persistenz & Defekt-Backup, Shortcut-Matching, Zeitfenster-Logik, atomares PNG-Schreiben, Updater-SemVer & SHA-256-Fail-Closed).
  - `npx tauri build --bundles nsis`: bestanden; erzeugt `Omega Pic Receive_0.1.0_x64-setup.exe` (3.66 MiB).
  - Live-Test der gebauten `.exe`: Erststart-Setup, Persistenz, Single-Instance, zweireitriges UI-Layout und `404`-Update-Handling visuell verifiziert; `WH_KEYBOARD_LL`-Installation bestätigt.

- **Offene Punkte & Risiken:**
  - Während des automatisierten Tests war die Windows-Sitzung gesperrt (`GetForegroundWindow == 0`), sodass echte entsperrte Tastatureingaben (`PrintScreen` + Windows-Snipping) auf dem Live-Desktop noch manuell nachzuprüfen sind.
  - Das öffentliche GitHub-Repository (`OmegaProjct/Omega-Pic-Receive`) wurde noch nicht angelegt/gepusht; daher ist der echte Download-/Installationspfad des In-App-Updaters noch gegen ein erstes veröffentlichtes Release (`v0.1.0`) zu verifizieren.
  - Das Live-Deployment auf `omegaprojects.de` steht bis zur ausdrücklichen Freigabe noch aus.
