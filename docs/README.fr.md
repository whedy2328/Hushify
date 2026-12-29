# Hushify · v1.0.0

[English](../README.md) · Français

Utilitaire Windows natif et léger en Rust qui met automatiquement Spotify en pause lorsqu'une autre application joue du son, puis reprend en silence. Interface compacte, filtres, zone de notification, langues et EcoQoS. Sans compte, télémétrie ni environnement d'exécution supplémentaire.

## Télécharger

[Hushify v1.0.0 pour Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Décompressez l'archive dans un dossier accessible en écriture et lancez `hushify.exe`. Pour mettre à jour, quittez l'ancienne version via la zone de notification et remplacez les fichiers. Les réglages sont conservés. L'exécutable n'est pas signé.

Le ZIP contient uniquement l'exécutable ; l'icône et les traductions sont intégrées. Les fichiers de configuration sont créés lors de l'enregistrement.

## Utilisation

- **Pause automatique :** activez et appliquez. Hushify reprend uniquement ses propres pauses; Spotify gère ses transitions audio.
- **Démarrage :** Hushify peut démarrer masqué. La lecture automatique attend Spotify déjà lancé; configurez séparément le démarrage de Spotify.
- **Filtres :** noms EXE séparés par des virgules. Les exclusions sont prioritaires; une liste d'autorisation vide permet les autres applications. Les exemples gris ne sont pas des règles.
- **Interruptions fréquentes :** trois pauses de la même app en une seconde affichent un dialogue au premier plan. Vous choisissez de l'exclure ou non.
- **Langues :** détection de la langue Windows au premier lancement, anglais en secours. Les deux fenêtres proposent 14 langues et mémorisent le choix.
- **Quitter :** depuis la fenêtre ou la zone de notification. Masquer laisse la surveillance active.
- **Thème :** l’interface et le menu des langues suivent automatiquement le mode clair ou sombre des applications Windows.

Seuil fixe de 0,01 %, échantillonnage de 50 ms sans délai supplémentaire. La réactivité dépend de Windows et Spotify. EcoQoS et priorité basse; `hushify.exe --normal-priority` pour diagnostiquer la latence. Spotify de bureau local et une session multimédia Windows sont requis. Spotify web et Connect distant ne sont pas pris en charge. Le son n'est ni enregistré, ni transmis, ni modifié.

## Compilation

Rust stable sous Windows : `cargo test --locked` et `cargo build --locked --release`. [Catalogue de traductions](../locales/catalog.txt).
