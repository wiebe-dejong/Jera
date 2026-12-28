# Een programma in de terminal krijgt geen klembord, getypte invoer of willekeurige app

## Context

Uitvoer in de terminal kan van iedereen komen, ook van een server of uit een bestand. Met stuurcodes kan die uitvoer meer dan tekst tonen.

## Besluit

- **Klembord** (`terminal.rs`, `config`): een programma mag het klembord vullen (OSC 52), nooit lezen. Anders kan het zonder dat ik het zie bij wachtwoorden.
- **Plakken** (`terminal/invoer.rs`, `plak_bytes`): vraagt een programma om haakjes om geplakte tekst, dan mag die tekst ze niet zelf sluiten. Wat erna kwam zou anders als getypt gelden. Daarom gaan `ESC` en `U+009B` eruit.
- **Links van een programma** (`terminal/link.rs`, `opgegeven_doel`): een link uit OSC 8 opent alleen het web of een bestand op deze Mac. Een ander soort link kan een app starten.

## Gevolgen

- `Osc52::OnlyCopy` niet verruimen.
- Een nieuw soort link in `opgegeven_doel` vraagt eerst de vraag wat die kan starten.
