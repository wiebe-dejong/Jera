# Opruimen raakt alleen wat van de sessie is, en mist niets

## Context

Sluit ik een sessie, dan stopt Jera ook de poorten en browsers die ze startte. De stand die Jera daarvan heeft, is een paar seconden oud. Ook kan een sessie tussendoor een andere terminal krijgen.

## Besluit

- **De andere sessies meegeven** (`venster/poortenpaneel.rs`, `ruim_op`): zonder die lijkt wat van een andere sessie is, soms van deze. De sessie zelf gaat er apart bij, want haar tab kan al weg zijn.
- **Opnieuw lezen voor het stoppen** (`venster/poortenpaneel.rs`, `ruim_op`): naast wat al bekend was, stopt Jera ook wat er sinds de laatste ronde bij kwam.
- **Een poort van Docker** (`venster/poortenpaneel.rs`, `stop_poort`): Jera wacht dan niet tot het proces weg is, want Docker zelf blijft draaien als zijn container stopt.
- **Een terminal die stopt** (`venster.rs`, `maak_terminal`): de sessie gaat alleen weg als ze deze terminal nog heeft en niet onderweg is van of naar de laptop. Anders verdwijnt ze terwijl ze net een andere terminal kreeg.
- **Terughalen van de laptop** (`venster/naar_laptop.rs`, `haal_terug`): eerst stopt de terminal hier, want die zou de sessie daar anders opnieuw starten.
- **Een sessie op de laptop sluiten** (`venster/sessielijst.rs`): zo'n sessie stopt niet hier. Eerst terughalen, anders blijft haar werk daar.

## Gevolgen

- Vergelijk bij een gebeurtenis van een terminal altijd de terminal, niet alleen het id van de sessie.
- Stop bij Docker nooit het proces zelf, alleen de container.
