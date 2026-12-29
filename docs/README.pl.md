# Hushify · v1.0.0

[English](../README.md) · Polski

Lekka, natywna aplikacja Windows napisana w Rust, która automatycznie wstrzymuje Spotify, gdy inna aplikacja odtwarza dźwięk, i wznawia w ciszy. Kompaktowy interfejs, filtry, zasobnik, języki i EcoQoS. Bez kont, telemetrii i dodatkowych środowisk wykonawczych.

## Pobierz

[Hushify v1.0.0 dla Windows x64](../dist/Hushify-v1.0.0-Windows-x64.zip) (Windows 10/11)

Rozpakuj do zapisywalnego folderu i uruchom `hushify.exe`. Przed aktualizacją zamknij starą wersję z zasobnika i zastąp pliki. Ustawienia zostaną zachowane. EXE nie jest podpisany.

ZIP zawiera tylko plik EXE; ikona i tłumaczenia są wbudowane. Pliki ustawień powstają podczas zapisywania preferencji.

## Użycie

- **Automatyczna pauza:** włącz i zastosuj. Hushify wznawia tylko własną pauzę; przejściami dźwięku zarządza Spotify.
- **Autostart:** Hushify może uruchamiać się w zasobniku. Autoodtwarzanie czeka na uruchomione Spotify; ustaw autostart Spotify osobno.
- **Filtry:** nazwy EXE oddzielone przecinkami. Wykluczenia mają pierwszeństwo; pusta lista zezwoleń dopuszcza pozostałe aplikacje. Szare przykłady nie są regułami.
- **Częste przerwy:** trzy pauzy z powodu jednej aplikacji w sekundę wyświetlają dialog na wierzchu. Ty decydujesz o wykluczeniu.
- **Język:** przy pierwszym uruchomieniu wykrywa język Windows, z angielskim jako rezerwą. Oba okna oferują 14 języków i zapisują wybór.
- **Zakończ:** przez okno lub zasobnik; ukrycie okna nie przerywa monitorowania.
- **Motyw:** interfejs i menu języka automatycznie dostosowują się do jasnego lub ciemnego trybu aplikacji Windows.

Stały próg 0,01%, próbkowanie co 50 ms, bez dodatkowych opóźnień. Czas reakcji zależy od Windows i Spotify. EcoQoS i niski priorytet; `hushify.exe --normal-priority` do diagnozy opóźnienia. Wymagany lokalny Spotify desktop z sesją multimedialną Windows. Spotify web i zdalny Spotify Connect nie są obsługiwane. Dźwięk nie jest nagrywany, przesyłany ani modyfikowany.

## Budowanie

Rust stable w Windows: `cargo test --locked` i `cargo build --locked --release`. [Katalog tłumaczeń](../locales/catalog.txt).
