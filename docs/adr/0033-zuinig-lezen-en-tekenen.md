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
- **De terminal tekent mee met het venster** (`venster/naast.rs`, `panelen`): hem met `cached` hergebruiken scheelt gemeten zo'n 0,6% van een kern zolang Claude bezig is, maar daarna weet het beeld niet dat de terminal de focus terugkreeg en komt getypte tekst niet aan. Ook ontbreekt de terminal dan voor een schermlezer.
- **Buiten beeld knippert niets** (`terminal.rs`, `knipper`): de cursor stopt met knipperen als de terminal sinds de vorige tik niet getekend is. Anders wekt elke terminal die ooit de focus had Jera twee keer per seconde, ook in een andere tab.
- **Alleen de rijen die te zien zijn** (`venster/bestandsboom.rs`, `boom`): een map met duizenden bestanden kost dan niet meer dan een kleine. `lees_map` vraagt macOS alleen bij een symlink nog apart of het een map is.
- **De titel van het venster** (`venster.rs`, `zet_venstertitel`): die gaat alleen naar macOS als hij anders is.
- **Mappen lezen op de achtergrond** (`venster/bestandsboom.rs`, `Tab::ververs`): een map op een trage schijf houdt het venster anders op. Een map die ik open, staat meteen open; de oude regels blijven staan tot de nieuwe er zijn. Elke lezing leest alle open mappen, dus een nieuwe vervangt de vorige: een oud antwoord kan geen nieuw bestand meer wegpoetsen. Wat intussen dicht is, telt niet meer mee.
- **De gekozen rij komt pas in beeld als ze er is** (`venster/toetsenbord.rs`, `toon_in_boom`): na plakken of hernoemen staat het bestand nog niet in de lijst. `toon` blijft daarom aan tot de rij gevonden is.

## Gevolgen

- Geef een los onderdeel geen eigen animatie voor bezig: gebruik `draai`.
- Voeg de lussen voor poorten en plaatjes niet samen.
