# Bewegen en lezen kosten zo min mogelijk

## Context

Elke stap van het boogje van bezig tekent het hele venster opnieuw. Jera staat de hele dag open, vaak achter een andere app.

## Besluit

- **36 stappen in 1,1 s** (`venster/volgen.rs`, `STAPPEN`, `STAP_ELKE`): het boogje draait in 36 stappen rond, want elke stap tekent het venster opnieuw. Met 12 stappen haperde het zichtbaar.
- **Alle boogjes gelijk** (`venster/volgen.rs`, `draai`, `STAP`): ze delen één stand, zodat één stap ze samen tekent.
- **Alleen als er een te zien is** (`venster/volgen.rs`, `volg`, `volg_boogje`): anders wacht de lus die draait op een sein.
- **Achter een andere app** (`venster/volgen.rs`, `volg_boogje`): het boogje gaat even snel rond, maar met stappen die twee keer zo groot zijn.
- **Een opname voor de film** (`venster/volgen.rs`, `draait`): het boogje draait dan door, ook als het venster achter een ander ligt.
- **Plaatjes los van poorten** (`venster/volgen.rs`, `volg_plaatjes`): ze hebben een eigen lus, want een agent-browser die niet antwoordt houdt anders de lijst met poorten op.

## Gevolgen

- Geef een los onderdeel geen eigen animatie voor bezig: gebruik `draai`.
- Voeg de lussen voor poorten en plaatjes niet samen.
