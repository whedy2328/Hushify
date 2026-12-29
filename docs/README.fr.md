<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Français

Utilitaire Windows natif et léger en Rust qui met automatiquement Spotify en pause lorsqu'une autre application joue du son, puis reprend en silence. Interface compacte, filtres, zone de notification, langues et EcoQoS. Sans compte, télémétrie ni environnement d'exécution supplémentaire.

> [!NOTE]
> **Projet réalisé en vibe coding avec l’IA.** Hushify a été conçu, dirigé et testé par [whedy2328](https://github.com/whedy2328), et développé avec l’aide de **ChatGPT**.

## Télécharger

[Hushify v1.0.0 pour Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Téléchargez `hushify.exe` dans un dossier accessible en écriture et lancez-le. Pour mettre à jour, quittez l’ancienne version via la zone de notification et remplacez l’exécutable. Les réglages sont conservés. L’exécutable n’est pas signé.

L’icône et les traductions sont intégrées à l’EXE. Les fichiers de configuration sont créés lors de l’enregistrement.

## Utilisation

- **Pause automatique :** Hushify met Spotify en pause automatiquement, ignore les sons système Windows et reprend uniquement ses propres pauses; Spotify gère les transitions.
- **Démarrage :** Hushify peut démarrer masqué. La lecture automatique attend Spotify sans limite, même s’il est lancé manuellement plus tard ; Hushify ne lance pas Spotify lui-même.
- **Filtres :** noms EXE séparés par des virgules. Les exclusions sont prioritaires; une liste d'autorisation vide permet les autres applications. Les exemples gris ne sont pas des règles.
- **Choisir des applications :** cliquez sur `+` à côté d’un filtre pour rechercher les exécutables actifs et ajouter plusieurs applications. La saisie manuelle reste possible ; Appliquer enregistre la sélection.
- **Réinitialiser :** rétablit après confirmation les paramètres par défaut, dont les filtres et le démarrage, en conservant la langue et les journaux existants.
- **Interruptions fréquentes :** Quatre pauses rapides de la même application ouvrent immédiatement un dialogue au premier plan. La fenêtre de détection s’adapte aux délais. L’application est ignorée temporairement jusqu’à votre décision; aucune exclusion permanente sans accord.
- **Langues :** détection de la langue Windows au premier lancement, anglais en secours. Les deux fenêtres proposent 14 langues et mémorisent le choix.
- **Quitter :** Quittez depuis la fenêtre ou la zone de notification. Si Fermer vers la zone de notification est activé, X masque la fenêtre; sinon, X quitte Hushify.
- **Thème :** l’interface et le menu des langues suivent automatiquement le mode clair ou sombre des applications Windows.
- **Mises à jour :** vérification GitHub une fois au démarrage ou manuellement, notification Windows si nouvelle version. Les mises à jour automatiques sont désactivées par défaut ; si activées, l’EXE est vérifié par SHA-256 et installé lorsque la fenêtre est réduite ou masquée.

Les paramètres avancés permettent de modifier la sensibilité, la durée sonore minimale, l’attente de silence et les filtres. Défauts : 0 %, son minimal 0 ms, silence 0 ms; échantillonnage 50 ms. La réactivité dépend de Windows et Spotify. EcoQoS et priorité basse; `hushify.exe --normal-priority` pour diagnostiquer la latence. Spotify de bureau local et une session multimédia Windows sont requis. Spotify web et Connect distant ne sont pas pris en charge. Le son n'est ni enregistré, ni transmis, ni modifié.

Le journal de diagnostic est désactivé par défaut. Activez-le dans les paramètres avancés pour enregistrer localement les noms EXE, réglages, pics audio et événements média à un intervalle cible de 20 ms. Deux fichiers de 8 Mio maximum : Hushify.log et Hushify.previous.log. Vérifiez le journal avant de le joindre volontairement à un ticket. Aucun audio, titre, URL ou chemin complet n'est enregistré.

## Compilation

Rust stable sous Windows : `cargo test --locked` et `cargo build --locked --release`. [Catalogue de traductions](../locales/catalog.txt).

## Licence et confidentialité

[Licence MIT](../LICENSE) · [Confidentialité](../PRIVACY.md)
