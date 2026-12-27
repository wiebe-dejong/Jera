# Bestandsacties overschrijven niets

## Context

Het menu en het slepen in Bestanden werken op echte bestanden, met namen die ik niet in de hand heb. macOS en `cp` hebben daarbij een paar valkuilen.

## Besluit

- **Pad als los argument** (`bewerk.rs`, `kopieer`, `KOPIEER`): het pad gaat als los argument naar `osascript`, dus geen teken erin telt als script.
- **Een map in zichzelf** (`bewerk.rs`, `plak`): slaat Jera over, want kopiëren houdt dan niet op.
- **Half gekopieerd** (`bewerk.rs`, `plak`): mislukt het kopiëren van een map, dan kan een deel er al staan. Dat blijft staan, en de melding is dan `niet alles gekopieerd`.
- **Alleen hoofdletters anders** (`bewerk.rs`, `hernoem`): op de meeste schijven is dat hetzelfde bestand. Jera vergelijkt daarom schijf en inode voor het `bestaat al` zegt.
- **Een kapotte link houdt zijn naam** (`bewerk.rs`, `vrije_naam`): ook een link naar iets wat weg is houdt de naam bezet, dus Jera kijkt met `symlink_metadata` en niet met `exists`.

## Gevolgen

- Zet een pad nooit in de tekst van een script.
- Vervang `symlink_metadata` niet door `exists`: dan overschrijft verplaatsen een kapotte link.
