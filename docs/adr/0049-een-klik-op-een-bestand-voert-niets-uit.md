# Een klik op een bestand voert nooit iets uit

## Context

Paden en links komen uit de terminal, uit markdown en uit artifacts, dus ook van anderen. Openen met de standaard-app van macOS kan code starten of een instelling installeren.

## Besluit

- **Alleen tonen in Finder** (`documenten/pad.rs`, `open_pad`): Jera opent een bestand in Documenten, of anders in de app die macOS ervoor heeft. Wat door te openen iets kan starten, toont Jera alleen in Finder.
- **Een link telt als zijn doel** (`documenten/pad.rs`, `open_pad`): `canonicalize` gaat voor de controle, zodat een link met een onschuldige naam niet om de controle heen gaat.
- **De lijst met soorten** (`documenten/pad.rs`, `SOORTEN`, `start_iets`): dit is wat macOS bij het openen uitvoert, installeert of doorstuurt, ook zonder het recht om uit te voeren. Een `.py` hoort erbij: na het installeren van Python opent die in Python Launcher, die hem uitvoert.
- **Links in markdown** (`documenten/markdown.rs`, `naar_buiten`): alleen `http`, `https` en `mailto` gaan naar macOS. Een ander soort link kan een app iets laten doen.
- **Afbeeldingen van internet** (`documenten/markdown.rs`, `bron`): Jera haalt ze niet op, want dat verklapt aan een ander dat ik dit lees. Er staat het icoon van een afbeelding in kleur `mute`. Een pad telt vanaf de map van het bestand.

## Gevolgen

- Elke nieuwe plek waar een bestand aan te klikken is, gaat door `open_pad`.
- Haal niets uit `SOORTEN` omdat het bestand niet uitvoerbaar is.
