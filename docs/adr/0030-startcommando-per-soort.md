# Elk programma start zo dat het met de sessie stopt en leesbaar blijft

## Context

Jera start elk programma via mijn eigen shell met een commando in tekst. Daarin komt soms het id van een gesprek dat uit een bestandsnaam of een database van een ander programma komt. Sommige programma's draaien standaard op een gedeelde server die na het sluiten doorwerkt.

## Besluit

- **Alleen echte ids in het commando** (`venster/soort.rs`, `is_id`, `Soort::commando`): een id heeft alleen tekens die in de shell niets betekenen en begint niet als een vlag. Wat geen id kan zijn, komt niet in het commando.
- **Programma ontbreekt of mislukt** (`venster/soort.rs`, `als_er`; `venster.rs`, `OpenenEvent::Terminal`): de melding blijft met `read -r` staan tot een Enter. Zo verdwijnt een teruggekomen sessie niet meteen weer.
- **Codex** (`venster/soort.rs`, `Soort::commando`): start met `--no-daemon`, want anders werkt de gedeelde server na het sluiten door aan de beurt. De titel is de standaard van Codex met het id van het gesprek erachter; `codex.rs` leest die.
- **Gebo** (`venster/soort.rs`, `Soort::commando`): start met `--standalone`, zodat de server met de sessie stopt. De gedeelde server werkt na het sluiten door aan de beurt.
- **Antigravity** (`venster/soort.rs`, `Soort::commando`): `agy` zet alleen een titel met een eigen `title`-commando. Dat gaat mee met `--settings`: dat geldt voor deze sessie en laat `settings.json` met rust. `antigravity.rs` leest de titel.
- **Verdergaan verandert de rest niet** (`venster/herstel.rs`, test `verder_in_een_gesprek`): verdergaan in een gesprek zet er alleen iets achter. Ook dan stopt het werk als de sessie sluit.
- **Of een gesprek van Gebo bestaat** (`venster/soort.rs`, `Soort::bestaat`): altijd ja, want Gebo meldt alleen een gesprek waarin al gewerkt is.
- **Oude sessies die nog draaien** (`venster/sessielijst.rs`, `laad_oud`): Jera haalt de eigen open gesprekken uit het blok oud, want van Codex, Antigravity en Gebo weet alleen Jera welk gesprek nu draait.

## Gevolgen

- Een nieuwe soort heeft een vlag nodig waarmee het werk met de sessie stopt, ook bij verdergaan.
- Verruim `is_id` niet met tekens die in een shell iets betekenen.
- De titels van Codex en Antigravity zijn een afspraak met `codex.rs` en `antigravity.rs`.
