<p align="center">
  <img src="assets/logo.png" alt="Omega Pic Receive Logo" width="128" height="128" />
</p>

<h1 align="center">Omega Pic Receive</h1>

<p align="center">
  <strong>Schlanke Open-Source-Windows-App für automatisches Screenshot-Speichern aus der Zwischenablage.</strong><br/>
  <em>Lightweight open-source Windows app that listens after PrintScreen (or a custom key) and saves new clipboard screenshots directly to disk.</em>
</p>

---

## Deutsch

**Omega Pic Receive** läuft unauffällig neben der Uhr im Windows-Infobereich. Sobald du die `Druck`-Taste (oder deine eigene Taste/Tastenkombination) drückst, öffnet die App ein kurzes Zeitfenster (Standard: 15 Sekunden). Erscheint in dieser Zeit ein **neues** Bild in der Zwischenablage, wird es automatisch und verlustfrei als PNG in deinem festgelegten Zielordner gespeichert.

### Funktionen
- **Erststart-Einrichtung:** Beim ersten Start wählst du direkt deinen Zielordner (Vorgabe: `<Benutzer>\Bilder\OmegaPicReceive`) und entscheidest optional über den Windows-Autostart.
- **Druck-Taste & freie Belegung:** Reagiert passiv auf `Druck` (`PrintScreen`), ohne das Windows-Ausschneidewerkzeug zu blockieren – und lässt sich in den Einstellungen auf beliebige Einzeltasten oder Tastenkombinationen umstellen.
- **Intelligentes Zeitfenster:** Ignoriert alte Bilder, die bereits vor dem Tastendruck in der Zwischenablage lagen, und speichert nur den neuen Screenshot atomar mit Zeitstempel (`OmegaPicReceive_YYYY-MM-DD_HH-MM-SS.png`).
- **System-Tray & Benachrichtigungen:** Läuft leise neben der Uhr mit Schnellmenü (Einstellungen, Ordner öffnen, Überwachung pausieren, Updates, Beenden) und optionaler Windows-Meldung bei Erfolg.
- **Integrierter Update-Check:** Prüft gegen öffentliche GitHub Releases, lädt neue Versionen per HTTPS herunter und verifiziert vor der Installation zwingend die SHA-256-Prüfsumme.

### Screenshots

| Erststart-Setup | Einstellungen & Status | Updates & Info |
| :---: | :---: | :---: |
| ![Setup](assets/screenshots/setup.png) | ![Einstellungen](assets/screenshots/settings.png) | ![Updates](assets/screenshots/updates.png) |

---

## English

**Omega Pic Receive** runs quietly in the Windows system tray. Whenever you press `PrintScreen` (or any custom key / shortcut configured in settings), it opens a short watch window (default: 15 seconds). As soon as a **new** image appears in the clipboard, it saves it automatically as a lossless PNG into your chosen folder.

### Features
- **First-Run Setup:** Guided folder selection on first launch (defaulting to `<User>\Pictures\OmegaPicReceive`) with an optional Windows autostart toggle.
- **PrintScreen & Custom Hotkeys:** Non-blocking listener that never interferes with Windows Snipping Tool, plus an in-app key recorder for single keys or modifier combinations.
- **Smart Clipboard Watch Window:** Ignores older images already sitting in your clipboard and saves only newly captured screenshots atomically with timestamps (`OmegaPicReceive_YYYY-MM-DD_HH-MM-SS.png`).
- **System Tray & Toast Feedback:** Unobtrusive clock-area icon with quick actions (Settings, Open Folder, Pause/Resume, Updates, Quit) and optional Windows toast notifications.
- **Built-In Updater:** Checks public GitHub Releases over HTTPS, shows download progress, and enforces SHA-256 checksum verification before launching the Windows installer.

---

## Entwicklung & Build / Build from Source

Voraussetzungen / Prerequisites: **Node.js 22+**, **Rust (stable)**, **Windows 10/11 (WebView2 + NSIS)**.

```powershell
npm ci
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
npx tauri build --bundles nsis
```

## Lizenz / License

Veröffentlicht unter der [MIT-Lizenz](LICENSE) / Licensed under the [MIT License](LICENSE).
