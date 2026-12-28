# De map van Claude Code op de achtergrond aan de eigen shell vragen

## Context

Met `CLAUDE_CONFIG_DIR` kan iemand de map van Claude Code verleggen. Een app uit Finder kent de variabelen van de shell niet. Een rc-bestand kan van alles doen: iets printen, blijven wachten of een achtergrondtaak starten.

## Besluit

- **Op de achtergrond** (`claude.rs`, `zoek_map`): Jera vraagt de map aan de shell zonder erop te wachten. Tot het antwoord er is, telt dat van de vorige keer.
- **Een grens aan het wachten** (`claude.rs`, `SHELL_WACHT`): de shell krijgt 10 seconden, want een rc-bestand kan ergens op wachten.
- **Twee merken** (`claude.rs`, `uit_shell`): een rc-bestand kan zelf ook iets printen, dus de map staat tussen twee merken.
- **Stoppen bij het tweede merk** (`claude.rs`, `uit_shell`): Jera leest niet tot het einde van de uitvoer, omdat een achtergrondtaak uit een rc-bestand die kan openhouden.
- **Een eigen sessie** (`claude.rs`, `uit_shell`): `setsid` in `pre_exec` zorgt dat straks alles tegelijk stopt, zoals `vraag_shell` in `klaar.rs` dat doet. De `unsafe` is veilig omdat `setsid` tussen fork en exec mag.
- **De groep stoppen** (`claude.rs`, `uit_shell`): `kill` met een negatief nummer raakt de hele groep. Dat is veilig zolang `kind` nog niet is opgehaald, want dan is het nummer nog van zijn eigen groep.

## Gevolgen

- `kill` moet voor `kind.wait()` blijven staan.
- Doe in `pre_exec` niets wat tussen fork en exec niet mag.
