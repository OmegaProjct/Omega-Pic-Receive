# Anforderungsvertrag: Omega Pic Receive

**Status:** Phase 1–4 lokal umgesetzt & geprüft; Phase 5–6 (öffentlicher GitHub-Push/Release & Homepage-Live-Deployment) bereit zur Freigabe  
**Datum:** 2026-12-11  
**Projektordner:** `c:\Users\Dave1\Coding\Omega Pic Recieve`  
**Zielplattform:** Windows 10 / Windows 11 (x86_64)  
**Lizenz / Veröffentlichung:** Open Source (MIT-Lizenz), öffentliches GitHub-Repository `OmegaProjct/Omega-Pic-Receive`

---

## 1. Ziel und Umfang

**Omega Pic Receive** ist eine schlanke, quelloffene Windows-Desktop-Anwendung auf Basis von Rust und Tauri v2. Sie läuft unauffällig im Infobereich (System Tray neben der Uhr), erkennt das Drücken einer konfigurierbaren Taste (Standard: Windows-`Druck`-Taste / `PrintScreen` oder freie Einzeltaste/Tastenkombination), überwacht daraufhin für ein kurzes Zeitfenster die Windows-Zwischenablage auf ein neues Screenshot-Bild und speichert dieses automatisch als verlustfreie PNG-Datei im festgelegten Zielordner ab.

### Enthalten im Umfang
- **Setup beim Erststart:** Geführte Ordnerwahl beim ersten Start mit vorausgefülltem Standardpfad `<User-Bilder>\OmegaPicReceive` und optionaler Aktivierung des Windows-Autostarts.
- **Passiver Tasten-Trigger + Zeitfenster:** Erkennung der `Druck`-Taste oder einer benutzerdefinierten Einzeltaste bzw. Tastenkombination, ohne Windows-eigene Screenshot-Werkzeuge zu blockieren, gefolgt von einem konfigurierbaren Überwachungsfenster (Standard: 15 Sekunden).
- **Zwischenablage-Erfassung & Speicherung:** Erkennung ausschließlich *neuer* Bilder in der Zwischenablage und atomares Speichern als verlustfreie PNG-Datei mit Zeitstempel.
- **System-Tray & Benachrichtigung:** Unauffälliger Betrieb neben der Uhr, Kontextmenü (Einstellungen öffnen, Zielordner öffnen, Überwachung pausieren, Update prüfen, Beenden) und kurze Windows-Benachrichtigung bei gespeichertem Bild oder verfügbarem Update.
- **In-App-Updater nach Omega-Orbit-Vorbild:** Prüfung auf neue Releases im öffentlichen GitHub-Repository, Fortschrittsanzeige beim Download, verpflichtende SHA-256-Prüfsummenvalidierung und Start des Windows-Installers direkt aus der App.
- **Open-Source-Dokumentation & Präsentation:** Zweisprachige Vorstellung (Deutsch / Englisch) in `README.md`, Lizenzdatei, Release-Workflow und Screenshots der fertigen App.
- **Omega Projects Homepage:** Eigener Projekteintrag inkl. Logo, zweisprachiger Beschreibung (DE/EN), Features, Screenshots und GitHub-/Download-Links in `Omega Projects Website/Neu`.

### Ausdrücklich ausgeschlossen
- Eigener Screenshot-Editor (Zuschneiden, Pfeile, Annotationen, OCR) – dafür bleiben bestehende Windows-Werkzeuge nutzbar.
- Cloud-Upload, Telemetrie, Nutzerkonten oder kostenpflichtige Funktionen.
- Native Unterstützung und Builds für macOS oder Linux (vorerst rein Windows; spätere Erweiterung nicht verbaut, aber nicht Teil dieses Vertrags).

---

## 2. Funktionale Anforderungen & beobachtbares Verhalten

| ID | Bereich | Erwartetes beobachtbares Verhalten | Fehlerfälle & Grenzverhalten |
| :--- | :--- | :--- | :--- |
| **REQ-01** | **Erststart-Setup** | Beim ersten Start ohne vorhandene Konfiguration öffnet sich das Setup-Fenster. Der Zielordner ist mit `<User-Bilder>\OmegaPicReceive` vorbelegt und kann über einen nativen Ordnerdialog geändert werden. Nach Bestätigung wird der Ordner bei Bedarf angelegt, die Konfiguration gespeichert und die Überwachung aktiviert. | Nicht beschreibbarer Pfad oder abgebrochener Dialog blockiert das Fortfahren mit verständlicher Meldung; bereits bestehende Konfiguration wird niemals überschrieben. |
| **REQ-02** | **Tasten-Auslöser (Standard & Custom)** | Standardmäßig reagiert die App auf `PrintScreen` (`VK_SNAPSHOT`). In den Einstellungen lässt sich eine neue Einzeltaste oder Tastenkombination (Modifikatoren + Taste) per Aufnahme-Feld festlegen und sofort neu aktivieren. | Die Taste darf Windows-eigene Werkzeuge (z. B. Ausschneiden und Skizzieren) nicht blockieren. Ungültige/leere Kombinationen oder Konflikte werden im UI gemeldet und fallen nicht still aus. |
| **REQ-03** | **Zeitfenster & Zwischenablage** | Mit dem Tastendruck startet ein konfigurierbares Zeitfenster (Standard: 15 s). Erscheint darin ein **neues** Bild in der Zwischenablage (veränderte Sequenznummer + Bildinhalt), wird es einmalig als `OmegaPicReceive_YYYY-MM-DD_HH-MM-SS.png` (bei Kollision mit Millisekunden/Zähler) gespeichert und das Zeitfenster beendet. | Liegt beim Tastendruck bereits ein altes Bild in der Zwischenablage, wird es **nicht** erneut gespeichert. Text/Dateien in der Zwischenablage werden ignoriert. Läuft das Zeitfenster ohne neues Bild ab, endet es still ohne Fehler. |
| **REQ-04** | **Atomares Speichern & Status** | Das PNG wird atomar (temporäre Datei + Umbenennung) geschrieben. Nach Erfolg erscheint optional eine kurze Windows-Benachrichtigung mit Dateiname und der letzte Speicher-Eintrag wird im App-Status angezeigt. | Fehlt Schreibrecht oder Speicherplatz, erscheint eine sichtbare Fehlermeldung (App-Status + Hinweis), ohne Teildateien zu hinterlassen. |
| **REQ-05** | **System Tray & Fenstersteuerung** | Die App nutzt das bereitgestellte Omega-Pic-Receive-Logo als Fenster- und Tray-Icon. Schließen (`X`) minimiert in den System Tray; über das Tray-Menü lassen sich Einstellungen öffnen, der Zielordner im Explorer öffnen, die Überwachung pausieren/fortsetzen, Updates prüfen und die App komplett beenden. | Eine zweite App-Instanz fokussiert statt Doppelstart die laufende Instanz (Single-Instance). |
| **REQ-06** | **Autostart & Konfiguration** | Einstellungen (Zielordner, Trigger-Taste, Zeitfenster-Dauer, Benachrichtigungen ein/aus, Autostart ein/aus, Update-Intervall) werden lokal persistent gespeichert und überleben Neustarts. | Korrupte Konfigurationsdatei wird nicht stillschweigend gelöscht; sie wird gesichert und mit klarer Meldung an den Nutzer behandelt. |
| **REQ-07** | **In-App-Updater (GitHub Releases)** | Analog zu `Omega Orbit` prüft die App gegen `https://api.github.com/repos/<owner>/<repo>/releases/latest`. Existiert eine höhere SemVer-Version, wird dies in der App (und optional per Benachrichtigung) gemeldet. Ein Klick lädt das Windows-Setup (`.exe`) per HTTPS mit Fortschrittsanzeige, prüft zwingend den SHA-256-Hash (aus Release-Digest oder `SHA256SUMS-*.txt`) und startet den Installer vor dem Beenden der App. | Bei `404` (noch kein Release) zeigt die App ruhig „Noch kein öffentliches Release“ statt eines Absturzes. Fehlt der SHA-256-Hash oder stimmt er nicht überein, wird der Download gelöscht und die Installation **hart blockiert** (Fail-Closed). |
| **REQ-08** | **Open Source & Release-Pipeline** | Öffentliches GitHub-Repository mit `LICENSE`, zweisprachiger `README.md` (DE + EN inkl. App-Screenshots), `CHANGELOG.md` / `CHANGELOG.en.md` und automatisierter GitHub-Actions-Release-Pipeline für Windows-Installer + `SHA256SUMS-<version>.txt`. | Keine Geheimnisse, Tokens oder private Pfade im öffentlichen Repository oder in Logs. |
| **REQ-09** | **Omega Projects Homepage** | Eigener Eintrag für `Omega Pic Receive` in `Omega Projects Website/Neu` mit Logo, zweisprachigen Texten (DE/EN), Features, App-Screenshots und Links auf GitHub-Repo & neuesten Release-Download. | Live-Deployment auf den VPS erst nach ausdrücklicher Freigabe durch David und bestandener lokaler Prüfung. |

---

## 3. Daten-, Sicherheits- und Qualitätsanforderungen

- **Keine Geheimnisse im Code/Repo:** Update-Client nutzt ausschließlich öffentliche HTTPS-Endpunkte ohne eingebettete Tokens.
- **Fail-Closed bei Updates:** Ausführung heruntergeladener `.exe`-Dateien ausschließlich nach exakter SHA-256-Übereinstimmung und HTTPS-Transport.
- **Pfad- und Dateisicherheit:** Kanonische Pfadauflösung für den Zielordner; keine Pfadtraversierung in Dateinamen; atomare Konfigurations- und Bildspeicherung.
- **UI-Qualitätsstandard:** Umsetzung des Omega-Designs passend zum Logo (dunkler Hintergrund, Cyan-/Spektrum-Akzente, hoher Kontrast >= 4.5:1, vollständige Zustände Idle/Hover/Focus-Visible/Loading/Error, Tastaturbedienbarkeit, `prefers-reduced-motion`).
- **Tauri-Capability-Prinzip:** Minimale Berechtigungen in Tauri-Capabilities (nur benötigte Dialog-, Opener-, Notification- und eigene App-Commands).

---

## 4. Geklärte Entscheidungen & offene Freigaben

1. **GitHub-Repository-Name (bestätigt):** `OmegaProjct/Omega-Pic-Receive` (öffentlich).
2. **Open-Source-Lizenz (bestätigt):** `MIT`.
3. **Autostart-Standard im Setup (bestätigt):** Option im Erststart-Setup und in den Einstellungen wählbar, standardmäßig **aus**.
4. **Live-Schaltung Homepage & GitHub-Push (`[OFFEN]`):** Öffentliches GitHub-Repo anlegen/pushen (inkl. Erstrelease `v0.1.0`) und Homepage-Live-Deployment auf `omegaprojects.de` erfolgen erst nach lokaler Fertigstellung und finaler Bestätigung durch David.

---

## 5. Abnahmekriterien und Prüfstatus (Stand 2026-12-11)

| Anforderung | Status | Nachweis & Grenzen |
| :--- | :--- | :--- |
| **REQ-01, REQ-06** | **erfüllt** | Rust-Unit-Tests (`config::tests::*`, 4/4 bestanden) + Live-Start der gebauten `.exe` mit Setup-Dialog, Speichern von `config.json` im Standardpfad `Pictures\OmegaPicReceive` und Autostart-Umschalter geprüft. |
| **REQ-02** | **teilweise** | Shortcut-Parser & Matching per Unit-Tests (`hotkey::tests::*`, 3/3 bestanden) sowie erfolgreiche `WH_KEYBOARD_LL`-Hook-Installation im Live-Prozess verifiziert. Echte entsperrte Tastendrücke am Desktop stehen wegen gesperrter Windows-Sitzung (`GetForegroundWindow == 0`) während des Tests noch aus. |
| **REQ-03, REQ-04** | **erfüllt (Logik/PNG)** / **teilweise (Live-Trigger)** | Zeitfenster-Zustandsmaschine (Baseline-Ignorierung, Nicht-Bild-Überspringen, Ablauf) und atomares PNG-Schreiben inkl. Kollisionsschutz per Unit-Tests (`clipboard_watcher::tests::*`, 3/3 bestanden) verifiziert; Live-Auslösung per physischem Tastendruck am entsperrten Desktop noch offen. |
| **REQ-05** | **erfüllt** | Single-Instance (`--show` bringt bestehende Instanz nach vorn), System-Tray-Erstellung, Logo-Icons und beide UI-Ansichten (`setup.png`, `settings.png`, `updates.png`) am gebauten Binary verifiziert. |
| **REQ-07** | **teilweise** | SemVer-Vergleich, exakter SHA-256-Parser und Fail-Closed-Validierung per Unit-Tests (`updater::tests::*`, 3/3 bestanden) + Live-404-Handhabung in `updates.png` verifiziert. Echter Download/Install gegen GitHub Release erst nach Veröffentlichung von `v0.1.0` prüfbar. |
| **REQ-08** | **teilweise (lokal bereit)** | `LICENSE`, `README.md` (DE/EN mit Screenshots), `CHANGELOG.md`, `CHANGELOG.en.md`, `.github/workflows/ci.yml` und `release.yml` erstellt; `npm run build`, `cargo test` (13/13) und `tauri build --bundles nsis` (`Omega Pic Receive_0.1.0_x64-setup.exe`, 3.66 MiB) grün. Öffentliches Repo anlegen & Push stehen noch bis zur Freigabe aus. |
| **REQ-09** | **teilweise (lokal vorbereitet)** | Logo, 3 Screenshots und `update-pic-receive.cjs` in `Omega Projects Website/Neu` angelegt sowie `src/data/seed-projects.json` aktualisiert. Live-Übernahme auf den VPS (`omegaprojects.de`) steht bis zur Freigabe aus. |
