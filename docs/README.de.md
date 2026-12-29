# Hushify · v1.0.0

[English](../README.md) · Deutsch

Kleines natives Windows-Programm in Rust, das Spotify automatisch pausiert, wenn eine andere App Ton abspielt, und bei Stille fortsetzt. Kompakte Oberfläche, App-Filter, Infobereich, mehrere Sprachen und EcoQoS. Keine Konten, Telemetrie oder zusätzlichen Laufzeiten.

## Download

[Hushify v1.0.0 für Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Entpacke das Archiv in einen beschreibbaren Ordner und starte `hushify.exe`. Beende vor einem Update die alte Version über das Symbol im Infobereich und ersetze die Dateien. Einstellungen bleiben erhalten. Die EXE ist nicht signiert.

Die ZIP-Datei enthält nur die EXE; Symbol und Übersetzungen sind eingebettet. Einstellungsdateien werden beim Speichern erstellt.

## Verwendung

- **Automatische Pause:** aktivieren und übernehmen. Hushify setzt nur eigene Pausen fort; Spotify steuert seine Audioübergänge.
- **Autostart:** Hushify kann verborgen starten. Autoplay wartet auf bereits gestartetes Spotify; dessen Autostart separat einrichten.
- **Filter:** EXE-Namen durch Kommas trennen. Ausnahmen haben Vorrang. Eine leere Erlaubnisliste lässt alle übrigen Apps zu. Graue Beispiele sind keine Regeln.
- **Häufige Unterbrechungen:** Drei Pausen derselben App in einer Sekunde öffnen einen Dialog im Vordergrund. Du entscheidest über das Ausschließen.
- **Sprache:** Beim ersten Start wird die Windows-Sprache gewählt, sonst Englisch als Ersatz. Beide Fenster bieten 14 Sprachen und speichern die Auswahl.
- **Beenden:** über Fenster oder Infobereich; Schließen des Fensters lässt die Überwachung weiterlaufen.
- **Design:** Oberfläche und Sprachmenü folgen automatisch dem hellen oder dunklen Windows-App-Modus.

Fester Schwellenwert 0,01 %, Abtastung alle 50 ms ohne zusätzliche Verzögerungen. Die Reaktionszeit hängt von Windows und Spotify ab. EcoQoS und niedrige Priorität; `hushify.exe --normal-priority` zur Latenzdiagnose. Lokales Desktop-Spotify mit Windows-Mediensitzung erforderlich. Web-Spotify und entferntes Spotify Connect werden nicht unterstützt. Ton wird weder aufgenommen, übertragen noch verändert.

## Kompilieren

Rust stable unter Windows: `cargo test --locked` und `cargo build --locked --release`. [Übersetzungskatalog](../locales/catalog.txt).
