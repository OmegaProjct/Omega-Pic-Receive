# Entwicklertagebuch: Omega Pic Receive

## 2026-12-25 — Bugfix: Tastenaufnahme, Escape-Abbruch & Hook-Fehleranzeige

- **Ursache:** Die Tastenaufnahme hing ausschließlich am globalen Windows-Hook (`WH_KEYBOARD_LL`); bei Hook-Ausfall oder Blockade reagierten weder neue Tasten noch Escape, Hook-Fehler gingen unsichtbar nach stderr, während der Aufnahme wurden Tasten an Buttons durchgereicht, und `Esc` mit gedrückter Zusatztaste wurde gebunden statt abzubrechen. Zudem war der Escape-Hinweis nur klein im Badge sichtbar.
- **Was wurde geändert:**
  - `src-tauri/src/hotkey.rs`: `HotkeyEvent::HookReady` / `HotkeyEvent::HookError` ergänzt; `Escape` bricht während der Aufnahme immer ab; `state.recording` wird nur bei erfolgreichem Event zurückgesetzt; während der Aufnahme werden abgefangene Tastendrücke (`LRESULT(1)`) nicht ans Fenster durchgereicht.
  - `src-tauri/src/lib.rs`: `hook_error` in `AppRuntime` und `AppStateSnapshot` aufgenommen, Hook-Start/Fehler und Hotkey-Wechsel ins `app.log` geschrieben sowie Command `set_hotkey` für die direkte Fenster-Aufnahme ergänzt.
  - `src/main.ts`: Direkte `keydown`-Aufnahme im Capture-Modus (inkl. Escape-Abbruch), sichtbare Hinweiszeile direkt unter den Schaltflächen, `(Esc)` auf dem Abbruch-Button, Speicher-/Abbruch-Rückmeldung als Banner und Anzeige von `hookError`.
  - Temporär erwogene Dauerüberwachung wurde nach Rücksprache wieder entfernt; Admin-Neustart wird erst nach Praxistest entschieden.
- **Ausgeführte Prüfungen & Ergebnisse:**
  - `npm run build` (`tsc && vite build`): bestanden (0 Fehler, 184 ms).
  - `cargo test --manifest-path src-tauri/Cargo.toml`: 14/14 Unit-Tests bestanden (0 Fehler).
- **Offene Punkte & Risiken:**
  - Live-Test beim Nutzer mit Vollbildspiel (insbesondere Test, ob Start per „Als Administrator ausführen“ den blockierten Tastendruck durchlässt) steht noch aus.
  - Keine neue Release-Version gebaut oder gepusht.

## 2026-12-11 — Homepage-Live-Veröffentlichung (Phase 6)

- **Was wurde geändert:**
  - Logo und 3 App-Screenshots für `Omega Projects Website/Neu` in UUID-benannte WebP-Dateien konvertiert und `update-pic-receive.cjs` + `seed-projects.json` auf alle 12 Sprachen (DE, EN, FR, ES, IT, PT, NL, RU, AR, JA, ZH, HI) erweitert.
  - Datenbank-Sicherung (`db-before-pic-receive-20261211.dump`) auf dem VPS erstellt, die 4 WebP-Assets nach `omega-nextjs:/app/content-media/` übertragen und den Eintrag `omega-pic-receive` per atomarer SQL-Transaktion in `omega_db` veröffentlicht.
- **Ausgeführte Prüfungen & Ergebnisse:**
  - Lokale Schemavalidierung (`validateDocument` + `missingTranslations` = `[]`) bestanden.
  - HTTPS-Live-Prüfung gegen `https://omegaprojects.de/`, `/projects/omega-pic-receive`, `/en/projects/omega-pic-receive` sowie alle 4 `/media/*.webp`-Assets erfolgreich (`HTTP 200`, `image/webp`).
- **Offene Punkte & Risiken:**
  - Lokaler Website-Ordner `Omega Projects Website/Neu` enthält weiterhin vorbereitende lokale Änderungen aus früheren Sitzungen (nicht angerührt / nicht neu gebaut, da Veröffentlichung direkt über CMS-Datenbank und Medien-Volume erfolgte).

## 2026-12-11 — Bugfix `0.1.1`: Zuverlässige Mehrfach- & Großbild-Erfassung

- **Ursache:** Nach dem ersten gespeicherten Screenshot (`5760x2160`) konnte das nachträgliche Auslesen eines `baseline_hash` im Async-Worker bereits den neu geschriebenen Screenshot erfassen (Rennen mit Windows-Zwischenablage) oder identische Desktop-Pixel verwerfen; zudem blockierte Standard-PNG-Kompression für ~50 MB Rohdaten den Watcher-Task synchron.
- **Was wurde geändert:**
  - `baseline_hash`-Vergleich aus `clipboard_watcher.rs` und `lib.rs` entfernt; Erfassung stützt sich nun ausschließlich auf die vor `CallNextHookEx` gelesene Windows-Sequenznummer (`GetClipboardSequenceNumber`).
  - `try_read_clipboard_image` + `save_rgba_as_png_atomic` in `tokio::task::spawn_blocking` ausgelagert und auf schnelle verlustfreie PNG-Kompression (`CompressionType::Fast`, `FilterType::Sub`) umgestellt.
  - Begrenztes `app.log` sowie sichtbares Nachreichen von Zwischenablage-Lesefehlern bei Zeitfenster-Ablauf ergänzt.
  - Version auf `0.1.1` erhöht (`package.json`, `Cargo.toml`, `tauri.conf.json`, `CHANGELOG.md`, `CHANGELOG.en.md`) und Release-Workflow auf automatische Changelog-Übernahme umgestellt.
- **Ausgeführte Prüfungen & Ergebnisse:**
  - `cargo test --release --manifest-path src-tauri/Cargo.toml`: 14/14 Tests bestanden (inkl. `multimonitor_5760x2160_png_save_is_fast_and_valid`).
  - Live-Praxistest auf dem Desktop (einschließlich Selbst-Update von `0.1.0` auf `0.1.1` nach Release) steht nach Abschluss des GitHub-Builds zur Bestätigung durch David aus.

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
