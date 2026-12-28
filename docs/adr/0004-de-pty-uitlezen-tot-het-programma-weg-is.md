# De pty blijven uitlezen tot het programma weg is

## Context

`tty::Pty` van `alacritty_terminal` stuurt bij het sluiten SIGHUP en wacht op de shell, maar leest de pty niet meer uit. macOS houdt een proces dat stopt vast tot zijn uitvoer gelezen is, dus dan blijven ze allebei hangen. Een programma kan ook duizenden keren per seconde iets melden.

## Besluit

- **Doorlezen bij het sluiten** (`terminal/shell.rs`, `Drop` van `Pty`): Jera leest de pty uit tot de shell en het programma weg zijn. Na 5 seconden (`STOPTIJD`) krijgen ze SIGKILL, na 10 seconden stopt Jera met lezen. Dit draait op de draad van de lezer.
- **De laatste uitvoer** (`terminal/shell.rs`, `start`): stopt de shell zelf, dan leest de lus eerst wat er nog ligt, zodat een laatste foutmelding in beeld komt.
- **Meldingen samenvoegen** (`terminal/shell.rs`, `Proxy`): een programma dat blijft schrijven, meldt zich duizenden keren per seconde. Wat de weergave nog niet zag, komt er niet nog eens bij.
- **Pas na het tekenen weer melden** (`terminal.rs`, `render` van `TerminalView`): pas bij het tekenen telt nieuwe uitvoer weer. Een sessie die niet in beeld is, meldt zich zo één keer en laat het venster daarna met rust.
- **Wanneer een terminal blijft staan** (`terminal.rs`, `blijft_staan` en `METEEN`): stopt een programma binnen 2 seconden zonder dat er iets getypt is, dan ging er iets mis en blijft de terminal staan. Een sessie die ik zelf afsloot gaat weg: met code 0, of met Ctrl-C of een ander stopsignaal. Een shell geeft bij het afsluiten de code van zijn laatste commando, dus daarbij telt alleen of hij meteen stopte.

## Gevolgen

- Haal het lezen niet uit de lus in `Drop`: dan kan het sluiten van een sessie blijven hangen.
- Roep `Proxy::gezien` alleen aan als de terminal echt getekend wordt.
