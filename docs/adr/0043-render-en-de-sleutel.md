# De sleutel van Render blijft in de sleutelhanger en gaat alleen naar Render

## Context

Jera leest de services van een project met de API-sleutel van de gebruiker. Die sleutel geeft toegang tot het account en mag niet in een bestand, een logboek of de lijst met processen komen.

## Besluit

- **Alleen lezen, sleutel in de sleutelhanger** (`render.rs`, `Render`): Jera leest alleen, met de API van Render (https://api-docs.render.com/reference/list-services en `/list-deploys`, gelezen 2026-12-25). De sleutel staat in de sleutelhanger van macOS, nooit in een bestand of het logboek.
- **Geen `Debug`** (`render.rs`, `Sleutel`): zo komt de sleutel niet per ongeluk ergens in te staan.
- **Welke tekens mogen** (`render.rs`, `Sleutel::uit`): alleen letters, cijfers, `_` en `-`, want de sleutel gaat in een opdracht van `security` en in een kop van HTTP.
- **Geen omleiding** (`render.rs`, `Render::new`): `max_redirects(0)` zorgt dat de sleutel alleen naar het ingestelde adres gaat.
- **Bewaren via de invoer** (`render.rs`, `bewaar_sleutel`): de sleutel gaat via de invoer van `security`. Wat in de argumenten van een programma staat, kan elk ander programma lezen.
- **Teruglezen** (`render.rs`, `bewaar_sleutel`): `security -i` meldt een mislukte opdracht niet, dus Jera leest de sleutel terug.
- **Code 44** (`render.rs`, `vergeet_sleutel`): `security` geeft 44 als de sleutel er al niet meer was. Dat telt als gelukt.
- **Niet op de main thread** (`render.rs`, `lees_sleutel`): het lezen kan wachten op de sleutelhanger.
- **Een vreemde cursor** (`render.rs`, `is_cursor`): een cursor uit het antwoord gaat terug in het adres. Staat er iets vreemds in, dan leest Jera niet verder.
- **Alleen het web** (`render.rs`, `web`): Jera opent alleen een adres uit het antwoord dat met `https://` begint.
- **Welke deploy telt** (`render.rs`, `regel`): de laatste. Een geannuleerde of vervangen deploy veranderde niets, dus dan telt die ervoor.

## Gevolgen

- Geef `Sleutel` geen `Debug` of `Display`, en zet hem nooit in de argumenten van een programma.
- Zet omleidingen niet aan zolang de sleutel in een kop meegaat.
- Verruim de tekens in `Sleutel::uit` en `is_cursor` niet zonder te kijken waar ze terechtkomen.
