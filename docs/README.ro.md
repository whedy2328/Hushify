<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Română

Utilitar Windows nativ și ușor, scris în Rust, care pune automat Spotify pe pauză când altă aplicație redă sunet și îl reia când se face liniște. Interfață compactă, filtre, tray, traduceri și EcoQoS. Fără conturi, telemetrie sau componente de rulare suplimentare.

> [!NOTE]
> **Proiect realizat prin vibe coding cu AI.** Hushify a fost conceput, coordonat și testat de [whedy2328](https://github.com/whedy2328) și dezvoltat cu ajutorul **ChatGPT**.

## Descărcare

[Hushify v1.0.0 pentru Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Descarcă `hushify.exe` într-un dosar inscriptibil și rulează-l. Pentru actualizare, închide versiunea veche din tray și înlocuiește executabilul. Setările sunt păstrate. Executabilul nu este semnat.

Pictograma și traducerile sunt încorporate în EXE. Fișierele de configurare apar la salvarea preferințelor.

## Utilizare

- **Pauză automată:** Hushify pune Spotify automat în pauză, ignoră sunetele de sistem Windows și reia doar pauzele inițiate de el.
- **Pornire:** opțional, Hushify pornește ascuns. Redarea automată așteaptă Spotify oricât, chiar dacă îl pornești manual mai târziu; Hushify nu lansează Spotify.
- **Filtre:** nume EXE separate prin virgule. Excluderile au prioritate, o listă de permisiuni goală permite restul aplicațiilor. Exemplele gri nu sunt reguli.
- **Alegerea aplicațiilor:** apasă `+` lângă un filtru pentru a căuta executabilele active și a adăuga mai multe aplicații. Poți tasta numele manual; Aplică salvează selecția.
- **Resetare:** după confirmare, revine la valorile implicite, inclusiv filtrele și pornirea, păstrând limba și jurnalele existente.
- **Întreruperi frecvente:** Patru pauze rapide ale aceleiași aplicații deschid imediat un dialog deasupra ferestrelor. Intervalul de detectare se adaptează întârzierilor. Aplicația este ignorată temporar până la decizie; excluderea permanentă necesită acordul.
- **Limbă:** la prima pornire este detectată limba Windows, cu engleza ca rezervă. Ambele ferestre oferă 14 limbi și rețin alegerea manuală.
- **Ieșire:** Ieșire din fereastră sau tray. Dacă minimizarea în tray la închidere este activă, X ascunde fereastra; altfel închide Hushify.
- **Temă:** interfața și meniul de limbă urmează automat tema luminoasă sau întunecată a aplicațiilor Windows.
- **Actualizări:** verifică GitHub o dată la pornire sau manual și anunță o versiune nouă prin Windows. Actualizarea automată este dezactivată implicit; dacă este activată, verifică EXE prin SHA-256 și instalează când fereastra este minimizată sau ascunsă.

În setările avansate poți modifica sensibilitatea, durata minimă a sunetului, timpul de liniște și filtrele. Implicit: 0%, sunet minim 0 ms, liniște 0 ms; eșantionare 50 ms. Reacția depinde de Windows și Spotify. EcoQoS și prioritate joasă; folosește `hushify.exe --normal-priority` pentru diagnosticarea întârzierii. Este necesar Spotify desktop local cu sesiune media Windows. Spotify web și Spotify Connect la distanță nu sunt acceptate. Sunetul nu este înregistrat, transmis sau modificat.

Jurnalul de diagnostic este implicit dezactivat. Activează-l în setările avansate pentru a înregistra numele EXE, setările, vârfurile audio și evenimentele media la un interval țintă de 20 ms. Două fișiere de maximum 8 MiB: Hushify.log și Hushify.previous.log. Verifică jurnalul înainte de atașarea voluntară la un issue. Nu se înregistrează audio, titluri, URL-uri sau căi complete.

## Compilare

Rust stable pe Windows: `cargo test --locked` și `cargo build --locked --release`. [Catalog de traduceri](../locales/catalog.txt).

## Licență și confidențialitate

[Licență MIT](../LICENSE) · [Confidențialitate](../PRIVACY.md)
