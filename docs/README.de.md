# Hushify · v1.0.0

[English](../README.md) · Deutsch

Kleines natives Windows-Programm in Rust, das Spotify automatisch pausiert, wenn eine andere App Ton abspielt, und bei Stille fortsetzt. Kompakte Oberfläche, App-Filter, Infobereich, mehrere Sprachen und EcoQoS. Keine Konten, Telemetrie oder zusätzlichen Laufzeiten.

## Download

[Hushify v1.0.0 für Windows x64](../dist/hushify.exe) (Windows 10/11)

Lade `hushify.exe` in einen beschreibbaren Ordner herunter und starte die Datei. Beende vor einem Update die alte Version über das Symbol im Infobereich und ersetze die EXE. Einstellungen bleiben erhalten. Die EXE ist nicht signiert.

Symbol und Übersetzungen sind in die EXE eingebettet. Einstellungsdateien werden beim Speichern erstellt.

## Verwendung

- **Automatische Pause:** Hushify pausiert Spotify automatisch, ignoriert Windows-Systemtöne und setzt nur eigene Pausen fort; Spotify steuert die Audioübergänge.
- **Autostart:** Hushify kann verborgen starten. Autoplay wartet auf bereits gestartetes Spotify; dessen Autostart separat einrichten.
- **Filter:** EXE-Namen durch Kommas trennen. Ausnahmen haben Vorrang. Eine leere Erlaubnisliste lässt alle übrigen Apps zu. Graue Beispiele sind keine Regeln.
- **Häufige Unterbrechungen:** Vier schnelle Pausen derselben App öffnen sofort einen Dialog im Vordergrund. Das Prüfintervall passt sich den Verzögerungen an. Bis zur Entscheidung wird die App vorübergehend ignoriert; ein dauerhafter Ausschluss erfordert Zustimmung.
- **Sprache:** Beim ersten Start wird die Windows-Sprache gewählt, sonst Englisch als Ersatz. Beide Fenster bieten 14 Sprachen und speichern die Auswahl.
- **Beenden:** Über Fenster oder Infobereich beenden. Ist „Beim Schließen in den Infobereich“ aktiv, blendet X das Fenster aus, sonst beendet X Hushify.
- **Design:** Oberfläche und Sprachmenü folgen automatisch dem hellen oder dunklen Windows-App-Modus.

Unter erweiterten Einstellungen sind Empfindlichkeit, Mindesttondauer, Wartezeit nach Stille und App-Filter einstellbar. Standard: 0,05 % Schwelle, 0 ms Mindestton, 100 ms Stille; 50 ms Abtastung. Die Reaktionszeit hängt von Windows und Spotify ab. EcoQoS und niedrige Priorität; `hushify.exe --normal-priority` zur Latenzdiagnose. Lokales Desktop-Spotify mit Windows-Mediensitzung erforderlich. Web-Spotify und entferntes Spotify Connect werden nicht unterstützt. Ton wird weder aufgenommen, übertragen noch verändert.

## Kompilieren

Rust stable unter Windows: `cargo test --locked` und `cargo build --locked --release`. [Übersetzungskatalog](../locales/catalog.txt).
