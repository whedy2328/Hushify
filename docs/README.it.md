# Hushify · v1.0.0

[English](../README.md) · Italiano

Utility nativa e leggera per Windows, scritta in Rust, che mette Spotify in pausa quando un'altra app riproduce audio e lo riprende nel silenzio. Interfaccia compatta, filtri, tray, lingue ed EcoQoS. Nessun account, telemetria o runtime aggiuntivo.

## Scarica

[Hushify v1.0.0 per Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Estrai l'archivio in una cartella scrivibile e avvia `hushify.exe`. Per aggiornare, chiudi la versione precedente dal tray e sostituisci i file. Le impostazioni restano salvate. L'eseguibile non è firmato.

Lo ZIP contiene solo l'eseguibile; l'icona e le traduzioni sono integrate. I file delle impostazioni vengono creati quando si salvano le preferenze.

## Uso

- **Pausa automatica:** attiva e applica. Hushify riprende solo la propria pausa; Spotify gestisce le transizioni audio.
- **Avvio:** Hushify può avviarsi nascosto. La riproduzione automatica attende Spotify già aperto; configura separatamente l'avvio di Spotify.
- **Filtri:** nomi EXE separati da virgole. Le esclusioni hanno priorità; una lista di app consentite vuota ammette le altre app. Gli esempi grigi non sono regole.
- **Interruzioni frequenti:** tre pause della stessa app in un secondo aprono un dialogo in primo piano. Decidi tu se escluderla.
- **Lingua:** al primo avvio viene rilevata la lingua Windows, con inglese come riserva. Entrambe le finestre offrono 14 lingue e salvano la scelta.
- **Esci:** dalla finestra o dal tray; nascondendo la finestra il monitoraggio continua.
- **Tema:** l'interfaccia e il menu della lingua seguono automaticamente la modalità chiara o scura delle app di Windows.

Soglia fissa 0,01%, campionamento ogni 50 ms senza attese extra. La risposta dipende da Windows e Spotify. EcoQoS e priorità bassa; `hushify.exe --normal-priority` per diagnosticare la latenza. Serve Spotify desktop locale con sessione multimediale Windows. Spotify web e Spotify Connect remoto non sono supportati. L'audio non viene registrato, trasmesso o modificato.

## Compilazione

Rust stable su Windows: `cargo test --locked` e `cargo build --locked --release`. [Catalogo traduzioni](../locales/catalog.txt).
