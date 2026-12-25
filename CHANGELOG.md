# Changelog

Alle wesentlichen Änderungen an **Omega Pic Receive** werden hier dokumentiert.

## [0.1.2] - 2026-12-25

#### Behoben
- **Zuverlässige Tastenaufnahme & Escape-Abbruch**: Die Tastenaufnahme funktioniert jetzt direkt im Einstellungsfenster – unabhängig davon, ob die Hintergrund-Tastenüberwachung aktiv ist. `Esc` bricht die Aufnahme zuverlässig ab (auch mit gedrückter Zusatztaste).
- **Sichtbarer Abbruch-Hinweis & Rückmeldung**: Klarer Hinweis zum Abbruch mit `Escape (Esc)` direkt unter den Schaltflächen sowie sichtbare Bestätigung nach dem Speichern oder Abbrechen.
- **Keine Fehlauslösungen während der Aufnahme**: Abgefangene Tasten (z. B. `Enter` oder `Leertaste`) lösen während der Aufnahme keine Schaltflächen mehr im Fenster aus.
- **Sichtbare Fehlerhinweise für die Tastenerkennung**: Wenn die Hintergrund-Tastenüberwachung nicht starten kann, wird der Fehler jetzt sichtbar in der App gemeldet und im Protokoll festgehalten.

## [0.1.1] - 2026-12-11

#### Behoben
- **Zuverlässige Erfassung bei Folgescreenshots**: Timing-Problem beim Auslesen des vorherigen Zwischenablage-Zustands behoben, das schnelle Screenshots oder unveränderte Bildbereiche fälschlich überspringen konnte.
- **Schnellere Verarbeitung bei Mehrmonitor-Auflösungen**: PNG-Speicherung großer Screenshots (z. B. 5760x2160) in einen Hintergrund-Worker ausgelagert und auf schnelle verlustfreie Kompression umgestellt, damit die Erfassung nicht blockiert.
- **Sichtbare Fehlerhinweise**: Fehler beim Lesen der Zwischenablage innerhalb des Zeitfensters werden nach Ablauf sichtbar gemeldet statt still zu verschwinden.

## [0.1.0] - 2026-12-11

#### Hinzugefügt
- **Erststart-Einrichtung**: Geführte Auswahl des Zielordners beim ersten Start mit Standardvorgabe `<User-Bilder>\OmegaPicReceive` und optionalem Windows-Autostart.
- **Druck-Taste & freie Tastenkombinationen**: Passive Tastenerkennung ohne Blockieren der Windows-Screenshot-Funktion sowie Aufnahme eigener Einzeltasten und Kombinationen.
- **Zeitfenster & automatische PNG-Speicherung**: Konfigurierbares Zeitfenster (Standard: 15 Sekunden), das ausschließlich neue Bilder aus der Zwischenablage atomar und verlustfrei mit Zeitstempel speichert.
- **Infobereich (System Tray) & Meldungen**: Unauffälliger Hintergrundbetrieb neben der Uhr mit Schnellmenü (Einstellungen, Ordner öffnen, Pausieren, Updates, Beenden) und Windows-Benachrichtigungen.
- **In-App-Updater**: Automatische und manuelle Prüfung gegen öffentliche GitHub Releases inklusive verpflichtender SHA-256-Prüfsummenkontrolle vor der Installation.
