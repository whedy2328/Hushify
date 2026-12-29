<p align="center">
  <img src="../assets/hushify.svg" width="112" alt="Hushify logo">
</p>

# Hushify · v1.0.0

[English](../README.md) · Polski

Lekka, natywna aplikacja Windows napisana w Rust, która automatycznie wstrzymuje Spotify, gdy inna aplikacja odtwarza dźwięk, i wznawia w ciszy. Kompaktowy interfejs, filtry, zasobnik, języki i EcoQoS. Bez kont, telemetrii i dodatkowych środowisk wykonawczych.

> [!NOTE]
> **Projekt stworzony metodą vibe coding z AI.** Hushify został wymyślony, kierowany i przetestowany przez [whedy2328](https://github.com/whedy2328) oraz opracowany z pomocą **ChatGPT**.

## Pobierz

[Hushify v1.0.0 dla Windows x64](https://github.com/whedy2328/Hushify/releases/latest) (Windows 10/11)

Pobierz `hushify.exe` do zapisywalnego folderu i uruchom go. Przed aktualizacją zamknij starą wersję z zasobnika i zastąp EXE. Ustawienia zostaną zachowane. EXE nie jest podpisany.

Ikona i tłumaczenia są wbudowane w EXE. Pliki ustawień powstają podczas zapisywania preferencji.

## Użycie

- **Automatyczna pauza:** Hushify automatycznie wstrzymuje Spotify, ignoruje dźwięki systemowe Windows i wznawia tylko własną pauzę.
- **Autostart:** Hushify może uruchamiać się w zasobniku. Autoodtwarzanie czeka na Spotify bez limitu czasu, również po późniejszym ręcznym uruchomieniu; Hushify sam nie uruchamia Spotify.
- **Filtry:** nazwy EXE oddzielone przecinkami. Wykluczenia mają pierwszeństwo; pusta lista zezwoleń dopuszcza pozostałe aplikacje. Szare przykłady nie są regułami.
- **Wybór aplikacji:** kliknij `+` obok filtra, aby wyszukać działające pliki EXE i dodać kilka aplikacji. Można nadal wpisywać nazwy ręcznie; Zastosuj zapisuje wybór.
- **Reset ustawień:** po potwierdzeniu przywraca wartości domyślne, w tym filtry i autostart, zachowując język i istniejące logi.
- **Częste przerwy:** Cztery szybkie pauzy spowodowane przez tę samą aplikację od razu wyświetlają dialog na wierzchu. Okno wykrywania dopasowuje się do opóźnień. Aplikacja jest tymczasowo ignorowana do decyzji; stałe wykluczenie wymaga zgody.
- **Język:** przy pierwszym uruchomieniu wykrywa język Windows, z angielskim jako rezerwą. Oba okna oferują 14 języków i zapisują wybór.
- **Zakończ:** Zakończ przez okno lub zasobnik. Jeśli zamykanie do zasobnika jest włączone, X ukrywa okno; w przeciwnym razie kończy Hushify.
- **Motyw:** interfejs i menu języka automatycznie dostosowują się do jasnego lub ciemnego trybu aplikacji Windows.
- **Aktualizacje:** sprawdza GitHub raz przy uruchomieniu lub ręcznie i powiadamia o nowej wersji przez Windows. Automatyczne aktualizacje są domyślnie wyłączone; po włączeniu EXE jest sprawdzany przez SHA-256 i instalowany, gdy okno jest zminimalizowane lub ukryte.

W ustawieniach zaawansowanych ustaw czułość, minimalny czas dźwięku, oczekiwanie na ciszę i filtry. Domyślne: 0%, dźwięk 0 ms, cisza 0 ms; próbkowanie co 50 ms. Czas reakcji zależy od Windows i Spotify. EcoQoS i niski priorytet; `hushify.exe --normal-priority` do diagnozy opóźnienia. Wymagany lokalny Spotify desktop z sesją multimedialną Windows. Spotify web i zdalny Spotify Connect nie są obsługiwane. Dźwięk nie jest nagrywany, przesyłany ani modyfikowany.

Dziennik diagnostyczny jest domyślnie wyłączony. Włącz go w ustawieniach zaawansowanych, aby lokalnie rejestrować nazwy EXE, ustawienia, szczyty audio i zdarzenia multimedialne z docelowym interwałem 20 ms. Dwa pliki do 8 MiB: Hushify.log i Hushify.previous.log. Przejrzyj dziennik przed dobrowolnym dołączeniem do zgłoszenia. Dźwięk, tytuły, adresy URL i pełne ścieżki nie są zapisywane.

## Budowanie

Rust stable w Windows: `cargo test --locked` i `cargo build --locked --release`. [Katalog tłumaczeń](../locales/catalog.txt).

## Licencja i prywatność

[Licencja MIT](../LICENSE) · [Prywatność](../PRIVACY.md)
