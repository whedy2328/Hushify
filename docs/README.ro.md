# Hushify · v1.0.0

[English](../README.md) · Română

Utilitar Windows nativ și ușor, scris în Rust, care pune automat Spotify pe pauză când altă aplicație redă sunet și îl reia când se face liniște. Interfață compactă, filtre, tray, traduceri și EcoQoS. Fără conturi, telemetrie sau componente de rulare suplimentare.

## Descărcare

[Hushify v1.0.0 pentru Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Extrage arhiva într-un dosar inscriptibil și rulează `hushify.exe`. Pentru actualizare, închide versiunea veche din tray și înlocuiește fișierele. Setările sunt păstrate. Executabilul nu este semnat.

Arhiva ZIP conține doar executabilul; pictograma și traducerile sunt încorporate. Fișierele de configurare apar la salvarea preferințelor.

## Utilizare

- **Pauză automată:** activează și aplică. Hushify reia doar pauzele inițiate de el; Spotify gestionează tranzițiile audio.
- **Pornire:** opțional, Hushify pornește ascuns. Redarea automată așteaptă Spotify deja pornit; configurează separat pornirea Spotify.
- **Filtre:** nume EXE separate prin virgule. Excluderile au prioritate, o listă de permisiuni goală permite restul aplicațiilor. Exemplele gri nu sunt reguli.
- **Întreruperi frecvente:** trei pauze ale aceleiași aplicații într-o secundă afișează un dialog deasupra ferestrelor. Alegi dacă o excluzi.
- **Limbă:** la prima pornire este detectată limba Windows, cu engleza ca rezervă. Ambele ferestre oferă 14 limbi și rețin alegerea manuală.
- **Ieșire:** din fereastră sau tray; ascunderea ferestrei continuă monitorizarea.
- **Temă:** interfața și meniul de limbă urmează automat tema luminoasă sau întunecată a aplicațiilor Windows.

Prag fix 0,01%, eșantionare la 50 ms, fără întârzieri suplimentare. Reacția depinde de Windows și Spotify. EcoQoS și prioritate joasă; folosește `hushify.exe --normal-priority` pentru diagnosticarea întârzierii. Este necesar Spotify desktop local cu sesiune media Windows. Spotify web și Spotify Connect la distanță nu sunt acceptate. Sunetul nu este înregistrat, transmis sau modificat.

## Compilare

Rust stable pe Windows: `cargo test --locked` și `cargo build --locked --release`. [Catalog de traduceri](../locales/catalog.txt).
