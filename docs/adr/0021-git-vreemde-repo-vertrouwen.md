# Jera leest een vreemde repo pas als hij geen programma's kan starten

## Context

Wie een map met `.git` krijgt, bijvoorbeeld als zip, krijgt ook de config van een ander. Daarin kan een programma staan dat al bij `git status` of `git fetch` start. Het paneel leest en haalt vanzelf op.

## Besluit

- **Eerst kijken** (`git/vertrouw.rs`, `mag_lezen`): lezen mag vanzelf als de config van de repo zelf geen programma's laat starten, of als ik in Claude Code al zei dat ik de map vertrouw.
- **Welke instellingen tellen** (`git/vertrouw.rs`, `programmas`): instellingen uit het bereik `local` en `worktree` die bij lezen of ophalen een programma starten. `core.fsmonitor` en hooks horen er niet bij: `commando` in `git/draai.rs` zet `core.fsmonitor` uit, en `fetch` in `git/acties.rs` zet de hooks uit bij het ophalen.
- **Ook ingesloten config** (`git/vertrouw.rs`, test `config_van_een_ander_start_niets`): een repo openen mag niets van een ander starten, ook niet via een ander configbestand met `include.path`.
- **Vertrouwen van Claude Code** (`git/vertrouw.rs`, `claude_config`): Claude Code bewaart welke mappen ik vertrouw in `.claude.json`, naast `~/.claude`, of in de verlegde map van `CLAUDE_CONFIG_DIR`.

## Gevolgen

- Komt er een git-commando bij dat vanzelf draait, controleer dan welke config daarbij een programma start en vul `programmas` aan.
- Zet `core.fsmonitor=false` en `core.hooksPath=/dev/null` niet weg: de lijst rekent erop.
