# Bewegen en lezen kosten zo min mogelijk

## Context

Elke stap van het boogje van bezig tekent het hele venster opnieuw. Jera staat de hele dag open, vaak achter een andere app.

## Besluit

- **Twaalf stappen in 1,1 s** (`venster/volgen.rs`, `STAPPEN`, `STAP_ELKE`): het boogje draait in 12 stappen rond, want elke stap tekent het venster opnieuw.
- **Alle boogjes gelijk** (`venster/volgen.rs`, `draai`, `STAP`): ze delen één stand, zodat één stap ze samen tekent.
- **Alleen als er een te zien is** (`venster/volgen.rs`, `volg`, `volg_boogje`): anders wacht de lus die draait op een sein.
- **Achter een andere app** (`venster/volgen.rs`, `volg_boogje`): het boogje gaat even snel rond, maar met stappen die twee keer zo groot zijn.
- **Een opname voor de film** (`venster/volgen.rs`, `draait`): het boogje draait dan door, ook als het venster achter een ander ligt.
- **Plaatjes los van poorten** (`venster/volgen.rs`, `volg_plaatjes`): ze hebben een eigen lus, want een agent-browser die niet antwoordt houdt anders de lijst met poorten op.
- **Het terminalbeeld wordt hergebruikt** (`venster/naast.rs`, `panelen`): GPUI tekent de terminal alleen opnieuw als er iets in verandert, dus een stap van het boogje raakt hem niet. Kijkt er een schermlezer mee, dan niet: bij hergebruik maakt GPUI de boom voor de schermlezer niet opnieuw, en dan zou de terminal daar ontbreken.
- **Buiten beeld knippert niets** (`terminal.rs`, `knipper`): de cursor stopt met knipperen als de terminal sinds de vorige tik niet getekend is. Anders wekt elke terminal die ooit de focus had Jera twee keer per seconde, ook in een andere tab.
- **Alleen de rijen die te zien zijn** (`venster/bestandsboom.rs`, `boom`): een map met duizenden bestanden kost dan niet meer dan een kleine. `lees_map` vraagt macOS alleen bij een symlink nog apart of het een map is.
- **De titel van het venster** (`venster.rs`, `render`): die gaat alleen naar macOS als hij anders is.

## Gevolgen

- Geef een los onderdeel geen eigen animatie voor bezig: gebruik `draai`.
- Voeg de lussen voor poorten en plaatjes niet samen.
