# Menu, thema en taal volgen de regels van macOS en GPUI

## Context

De menubalk, de kleuren en de taal lopen via AppKit, GPUI en GPUI Kit. Die hebben eigen regels die in de code van Jera niet te zien zijn.

## Besluit

- **Acties na de klik** (`instellingen.rs`, `straks`; `documenten/markdown.rs`, `link`): een actie die het venster nodig heeft gaat door `defer`. Tijdens de actie of de klik is het venster bezig en kan het zichzelf niet bijwerken.
- **Grijs in het menu** (`instellingen.rs`, `actions!`): `ToonGit`, `ToonBestanden` en `ToonPoorten` staan grijs in het menu zonder `on_action` in `venster.rs`. Voor `ZoekTerminal`, `LettersGroter`, `LettersKleiner`, `LettersGewoon` en `NaarTerminal` doet `Hoofd` in `melden.rs` dat.
- **Tab in de terminal** (`instellingen.rs`, `init`): `tab` en `shift-tab` staan in de context `Terminal` op `NoAction`. GPUI Kit maakt er anders een focussprong van; in de terminal gaan ze naar de sessie.
- **Venster en Help staan achteraan** (`instellingen.rs`, `menu`): macOS zet zelf de open vensters in het ene menu en het zoekveld in het andere. Jera wijst ze aan als voorlaatste en laatste menu.
- **Over Jera** (`instellingen.rs`, `over_jera`): Jera geeft naam en versie zelf mee, want een build zonder Jera.app kent die niet. De `unsafe` is veilig omdat de sleutels van AppKit zijn en bij elk ervan een `NSString` hoort.
- **Kleuren van GPUI Kit** (`thema.rs`, `zet_kit`): de cursor van een invoerveld krijgt zijn kleur van GPUI Kit, dat van zichzelf licht is. Hier volgt die `ink`. Een tabel in markdown krijgt zo `bg`, en het label van een codeblok de letter van Jera.
- **ANSI-kleuren** (`thema.rs`, `Thema::ansi`): de 16 kleuren van de terminal zijn geen token in het design system, want Claude Code zet zelf zijn kleuren.
- **Regelhoogte van het invoerveld** (`openen.rs`, `REGEL`): is een vaste maat in punten. Met een regelhoogte in verhouding tot de letter tekent het veld zijn tekst te laag.
- **Taal in tests** (`taal.rs`, `TEST_ENGELS`): tests draaien naast elkaar, dus elke test heeft haar eigen taal in een `thread_local`.

## Gevolgen

- Een nieuw menu achter Venster of Help verschuift welke menu's macOS vult.
- Een nieuwe actie in het menu blijft grijs tot een venster haar afhandelt.
