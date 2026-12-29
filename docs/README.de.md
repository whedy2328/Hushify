<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Deutsch

Kleines natives Windows-Programm in Rust, das Spotify automatisch pausiert, wenn eine andere App Ton abspielt, und bei Stille fortsetzt. Kompakte Oberfläche, App-Filter, Infobereich, mehrere Sprachen und EcoQoS. Keine Konten, Telemetrie oder zusätzlichen Laufzeiten.

> [!NOTE]
> **Vibe Coding mit KI.** Hushify wurde von [whedy2328](https://github.com/whedy2328) konzipiert, geleitet und getestet sowie mithilfe von **ChatGPT** entwickelt.

## Download

[Hushify v1.0.0 für Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Lade `hushify.exe` in einen beschreibbaren Ordner herunter und starte die Datei. Beende vor einem Update die alte Version über das Symbol im Infobereich und ersetze die EXE. Einstellungen bleiben erhalten. Die EXE ist nicht signiert.

Symbol und Übersetzungen sind in die EXE eingebettet. Einstellungsdateien werden beim Speichern erstellt.

## Verwendung

- **Automatische Pause:** Hushify pausiert Spotify automatisch, ignoriert Windows-Systemtöne und setzt nur eigene Pausen fort; Spotify steuert die Audioübergänge.
- **Autostart:** Hushify kann verborgen starten. Autoplay wartet ohne Zeitlimit auf Spotify, auch bei späterem manuellem Start; Hushify startet Spotify nicht selbst.
- **Filter:** EXE-Namen durch Kommas trennen. Ausnahmen haben Vorrang. Eine leere Erlaubnisliste lässt alle übrigen Apps zu. Graue Beispiele sind keine Regeln.
- **Apps auswählen:** Klicke neben einem Filter auf `+`, um laufende EXE-Dateien zu suchen und mehrere Apps hinzuzufügen. Manuelle Eingabe bleibt möglich; Übernehmen speichert die Auswahl.
- **Zurücksetzen:** stellt nach Bestätigung die Standardeinstellungen einschließlich Filter und Autostart wieder her; Sprache und vorhandene Protokolle bleiben erhalten.
- **Häufige Unterbrechungen:** Vier schnelle Pausen derselben App öffnen sofort einen Dialog im Vordergrund. Das Prüfintervall passt sich den Verzögerungen an. Bis zur Entscheidung wird die App vorübergehend ignoriert; ein dauerhafter Ausschluss erfordert Zustimmung.
- **Sprache:** Beim ersten Start wird die Windows-Sprache gewählt, sonst Englisch als Ersatz. Beide Fenster bieten 14 Sprachen und speichern die Auswahl.
- **Beenden:** Über Fenster oder Infobereich beenden. Ist „Beim Schließen in den Infobereich“ aktiv, blendet X das Fenster aus, sonst beendet X Hushify.
- **Design:** Oberfläche und Sprachmenü folgen automatisch dem hellen oder dunklen Windows-App-Modus.
- **Updates:** GitHub einmal beim Start oder manuell prüfen; Windows meldet neue Versionen. Automatische Updates sind standardmäßig aus; bei Aktivierung wird die EXE per SHA-256 geprüft und bei minimiertem oder verborgenem Fenster installiert.

Unter erweiterten Einstellungen sind Empfindlichkeit, Mindesttondauer, Wartezeit nach Stille und App-Filter einstellbar. Standard: 0 % Schwelle, 0 ms Mindestton, 0 ms Stille; 50 ms Abtastung. Die Reaktionszeit hängt von Windows und Spotify ab. EcoQoS und niedrige Priorität; `hushify.exe --normal-priority` zur Latenzdiagnose. Lokales Desktop-Spotify mit Windows-Mediensitzung erforderlich. Web-Spotify und entferntes Spotify Connect werden nicht unterstützt. Ton wird weder aufgenommen, übertragen noch verändert.

Das Diagnoseprotokoll ist standardmäßig deaktiviert. Aktiviere es in den erweiterten Einstellungen, um EXE-Namen, Einstellungen, Audiopegel und Medienereignisse im Zielintervall von 20 ms lokal zu erfassen. Zwei Dateien mit je maximal 8 MiB: Hushify.log und Hushify.previous.log. Vor dem freiwilligen Anhängen an ein Issue bitte prüfen. Audio, Titel, URLs und vollständige Pfade werden nicht aufgezeichnet.

## Kompilieren

Rust stable unter Windows: `cargo test --locked` und `cargo build --locked --release`. [Übersetzungskatalog](../locales/catalog.txt).

## Lizenz und Datenschutz

[MIT-Lizenz](../LICENSE) · [Datenschutz](../PRIVACY.md)
