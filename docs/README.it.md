<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Italiano

Utility nativa e leggera per Windows, scritta in Rust, che mette Spotify in pausa quando un'altra app riproduce audio e lo riprende nel silenzio. Interfaccia compatta, filtri, tray, lingue ed EcoQoS. Nessun account, telemetria o runtime aggiuntivo.

> [!NOTE]
> **Progetto realizzato con vibe coding e IA.** Hushify è stato ideato, diretto e testato da [whedy2328](https://github.com/whedy2328), e sviluppato con l’aiuto di **ChatGPT**.

## Scarica

[Hushify v1.0.0 per Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Scarica `hushify.exe` in una cartella scrivibile e avvialo. Per aggiornare, chiudi la versione precedente dal tray e sostituisci l’eseguibile. Le impostazioni restano salvate. L’eseguibile non è firmato.

L’icona e le traduzioni sono integrate nell’EXE. I file delle impostazioni vengono creati quando si salvano le preferenze.

## Uso

- **Pausa automatica:** Hushify mette automaticamente Spotify in pausa, ignora i suoni di sistema Windows e riprende solo la propria pausa; Spotify gestisce le transizioni.
- **Avvio:** Hushify può avviarsi nascosto. La riproduzione automatica attende Spotify senza limiti, anche se avviato manualmente più tardi; Hushify non avvia Spotify da solo.
- **Filtri:** nomi EXE separati da virgole. Le esclusioni hanno priorità; una lista di app consentite vuota ammette le altre app. Gli esempi grigi non sono regole.
- **Scegli app:** premi `+` accanto a un filtro per cercare gli eseguibili attivi e aggiungere più app. È possibile inserire i nomi a mano; Applica salva la selezione.
- **Ripristina impostazioni:** ripristina i valori predefiniti dopo la conferma, inclusi filtri e avvio, conservando lingua e registri esistenti.
- **Interruzioni frequenti:** Quattro pause rapide della stessa app aprono subito un dialogo in primo piano. L’intervallo di rilevamento si adatta ai ritardi. L’app viene ignorata temporaneamente fino alla decisione; nessuna esclusione permanente senza consenso.
- **Lingua:** al primo avvio viene rilevata la lingua Windows, con inglese come riserva. Entrambe le finestre offrono 14 lingue e salvano la scelta.
- **Esci:** Esci dalla finestra o dal tray. Con la chiusura nell'area di notifica attiva, X nasconde la finestra; altrimenti chiude Hushify.
- **Tema:** l'interfaccia e il menu della lingua seguono automaticamente la modalità chiara o scura delle app di Windows.
- **Aggiornamenti:** controllo GitHub una volta all’avvio o manualmente, notifica Windows per nuove versioni. Gli aggiornamenti automatici sono disattivati per impostazione predefinita; se attivi, l’EXE viene verificato tramite SHA-256 e installato a finestra ridotta o nascosta.

Nelle impostazioni avanzate puoi modificare sensibilità, durata minima del suono, attesa di silenzio e filtri. Predefiniti: 0%, suono minimo 0 ms, silenzio 0 ms; campionamento 50 ms. La risposta dipende da Windows e Spotify. EcoQoS e priorità bassa; `hushify.exe --normal-priority` per diagnosticare la latenza. Serve Spotify desktop locale con sessione multimediale Windows. Spotify web e Spotify Connect remoto non sono supportati. L'audio non viene registrato, trasmesso o modificato.

Il registro diagnostico è disattivato per impostazione predefinita. Attivalo nelle impostazioni avanzate per registrare localmente nomi EXE, impostazioni, picchi audio ed eventi multimediali con intervallo obiettivo di 20 ms. Due file fino a 8 MiB: Hushify.log e Hushify.previous.log. Controlla il registro prima di allegarlo volontariamente a una issue. Audio, titoli, URL e percorsi completi non vengono registrati.

## Compilazione

Rust stable su Windows: `cargo test --locked` e `cargo build --locked --release`. [Catalogo traduzioni](../locales/catalog.txt).

## Licenza e privacy

[Licenza MIT](../LICENSE) · [Privacy](../PRIVACY.md)
