# Jera vindt programma's via de eigen shell en start nooit het nepprogramma git

## Context

Een app uit Finder krijgt een kaal PATH, en gebruikers stellen programma's en sleutels in hun shell in. Zonder de Command Line Tools is `/usr/bin/git` een nepprogramma dat bij elke aanroep het installatievenster van macOS opent.

## Besluit

- **PATH uit de shell, git van een echte plek** (`programma.rs`, `lees_path` en `git_pad`): Jera vraagt het PATH aan de eigen shell en start `/usr/bin/git` nooit.
- **De echte git van Apple** (`programma.rs`, `GIT_APPLE`): deze paden zijn de git van de Command Line Tools of van Xcode, niet het nepprogramma.
- **Vaste plekken** (`programma.rs`, `VAST`): `/opt/homebrew/bin` en `/usr/local/bin` tellen zolang de shell nog niet antwoordde, en ook als haar PATH ze mist.
- **PATH voor een kindproces** (`programma.rs`, `commando`): elk programma krijgt het PATH van de gebruiker mee, zodat ook wat het zelf start (hooks, helpers) gevonden wordt. Is het programma er niet, dan mislukt het starten.
- **Claude Code na de installatie** (`programma.rs`, `vind`; `klaar.rs`, `CLAUDE_IN_PATH`): het installatiescript zet `claude` in `~/.local/bin` of `~/.claude/local`, ook als het PATH dat nog niet kent. Jera kijkt daar zelf, en zet die mappen voor een commando achter het PATH zolang de shell `claude` niet kent. De twee plekken staan op beide plaatsen.
- **Installatiecommando** (`klaar.rs`, `INSTALLEER_CLAUDE`): dit komt uit https://code.claude.com/docs/en/setup, gelezen op 2026-12-25.
- **Niet op de main thread** (`klaar.rs`, `lees`; `programma.rs`, `lees_path`): dit kan seconden duren. Wat niet te controleren is, telt niet als ontbrekend.
- **Opnieuw vragen met `type`** (`klaar.rs`, `lees`): vindt Jera een programma niet, dan is er misschien net iets in het PATH bij gekomen, of is het een functie of alias.
- **Login via de shell** (`klaar.rs`, `lees`): `claude auth status` loopt via de shell, want daar kan ook een sleutel staan. Een versie die het commando niet kent, zegt niets; dan is de login onbekend.
- **Eén vraag aan de shell** (`programma.rs`, `vraag_shell`): het PATH, de map van Claude Code en wat er in `klaar.rs` nagekeken wordt gaan langs dezelfde functie. Ze start in de thuismap, zoals een nieuwe terminal, en wacht nooit langer dan de grens die ze meekrijgt.
- **Twee merken om het antwoord** (`programma.rs`, `vraag_shell`): een rc-bestand kan zelf ook iets printen, dus alleen de tekst tussen de merken telt.
- **Stoppen bij het tweede merk** (`programma.rs`, `vraag_shell`): Jera leest niet tot het einde van de uitvoer, omdat een achtergrondtaak uit een rc-bestand die kan openhouden. Daarom gaat deze vraag niet door `uitvoer` in `proces.rs`, dat wel tot het einde leest.
- **Een eigen sessie voor de shell** (`programma.rs`, `vraag_shell`): door `setsid` vraagt niets erin iets aan de terminal waaruit Jera startte, en stopt straks alles tegelijk. `setsid` mag tussen fork en exec; iets anders hoort daar niet.
- **De hele groep stoppen** (`programma.rs`, `vraag_shell`): `kill` op het negatieve pid is veilig omdat `kind` nog niet is opgehaald. Het nummer is dan nog van zijn eigen groep.
- **`getpwuid`** (`programma.rs`, `shell`): het antwoord wordt gelezen voor een andere aanroep het kan overschrijven.

## Gevolgen

- Start git altijd met `programma::git`, nooit met `/usr/bin/git`.
- Roep `wait` in `vraag_shell` pas aan na de `kill` van de groep.
- Verandert het installatiescript zijn plek, pas dan `vind` en `CLAUDE_IN_PATH` allebei aan.
