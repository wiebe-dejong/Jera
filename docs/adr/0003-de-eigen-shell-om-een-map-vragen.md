# De map van Claude Code op de achtergrond aan de eigen shell vragen

## Context

Met `CLAUDE_CONFIG_DIR` kan iemand de map van Claude Code verleggen. Een app uit Finder kent de variabelen van de shell niet. Een rc-bestand kan van alles doen: iets printen, blijven wachten of een achtergrondtaak starten.

## Besluit

- **Op de achtergrond** (`claude.rs`, `zoek_map`): Jera vraagt de map aan de shell zonder erop te wachten. Tot het antwoord er is, telt dat van de vorige keer.
- **Een grens aan het wachten** (`claude.rs`, `SHELL_WACHT`): de shell krijgt 10 seconden, want een rc-bestand kan ergens op wachten.
- **Dezelfde vraag als voor het PATH** (`claude.rs`, `uit_shell`): `vraag_shell` in `programma.rs` stelt de vraag. ADR 0045 zegt hoe die een rc-bestand overleeft dat print, wacht of een achtergrondtaak start.
- **Geen antwoord of geen map** (`claude.rs`, `uit_shell`): antwoordt de shell niet, dan blijft de map van de vorige keer staan. Antwoordt ze dat er geen is, dan geldt `~/.claude` weer.

## Gevolgen

- Houd in `uit_shell` geen antwoord en geen map uit elkaar.
