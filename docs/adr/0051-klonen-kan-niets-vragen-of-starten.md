# Klonen kan geen vlag krijgen en blijft niet hangen

## Context

Het adres om te klonen plak ik van elders, en git of ssh kunnen er een vlag of een commando in lezen. Een verbinding die stilvalt laat git zonder grens wachten.

## Besluit

- **Het adres is nooit een vlag** (`openen.rs`, `kloon_in`): na `--` is niets meer een vlag, en met `GIT_ALLOW_PROTOCOL=https:ssh` volgt git zelf ook alleen https en ssh.
- **Grens via de omgeving** (`openen.rs`, `met_grens`): de grens op stilstand gaat via `GIT_CONFIG_*` en `GIT_SSH_COMMAND`, want `gh` start git zelf.
- **Eigen ssh-commando** (`openen.rs`, `met_grens`): wie zelf `GIT_SSH_COMMAND` of `core.sshCommand` instelde, houdt dat.
- **Stil, niet traag** (`openen.rs`, `met_grens`, `STILSTAND`): de grens is 1 byte per seconde gedurende 120 seconden, want een server die een grote repo klaarzet stuurt af en toe een paar bytes.
- **Opnieuw met dezelfde naam** (`openen.rs`, `maak_project`): mislukt `git init`, dan haalt `remove_dir` de nieuwe map weg, zodat het nog een keer kan. Een map met iets erin blijft staan.
- **Toestemming van macOS** (`openen.rs`, `toegang`): macOS kan bij het lezen van een map om toestemming vragen, dus dit gaat niet op de main thread.
- **Een map die er nu niet is** (`openen.rs`, `lees_recent`): blijft in `recent.json`, want die kan op een schijf staan die straks weer aangesloten wordt.
- **`gh` uitgelogd** (`openen.rs`, `gh_fout`): met code 4 vraagt `gh` om in te loggen.
- **`gh` net geïnstalleerd** (`openen.rs`, `GitHub::lees`): vindt Jera `gh` niet, dan leest hij het PATH opnieuw, want misschien is het er net bij gekomen.

## Gevolgen

- Een nieuwe aanroep van git met een adres heeft ook `--` en `GIT_ALLOW_PROTOCOL` nodig.
- Een grens op snelheid in plaats van stilstand breekt het klonen van grote repo's.
