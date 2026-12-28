# Toetsen en muis sturen volgens xterm, tekst via macOS

## Context

Een programma in de terminal verwacht de codes van xterm. Tegelijk moeten accenten, andere schriften en tekens met Option werken zoals in een gewone Mac-app.

## Besluit

- **De bron** (`terminal/invoer.rs`, `toets` en `wiel_bytes`): de codes volgen xterm (ctlseqs): "PC-Style Function Keys" voor toetsen, "Mouse Tracking" en "Alternate Scroll Mode" voor het wieltje.
- **Gewone tekst** (`terminal/invoer.rs`, `Toets::Tekst`): die komt via de invoermethode van macOS, zodat accenten en andere schriften werken.
- **Een letter vasthouden** (`terminal.rs`, `on_key`): Jera herhaalt de letter zelf. Van macOS zou er een lijst met accenten komen.
- **Option is Meta** (`terminal/invoer.rs`, `typt_met_option`): behalve waar iemand op zijn toetsenbord een teken typt dat hij in een terminal nodig heeft: een dode toets (Option-e), ASCII en de euro (`@` en `[` op een Duits toetsenbord) en de letters van het Pools. Het Pools heeft ook op andere toetsen letters; die blijven Meta.
- **Dode toets herkennen** (`terminal/invoer.rs`, `typt_met_option`): GPUI geeft dan het accent met een vaste spatie erachter.
- **Option-spatie** (`terminal/invoer.rs`, `toets`): dat wordt een gewone spatie. De vaste spatie van macOS ziet een shell als letter.
- **Pijlen en functietoetsen als tekst** (`terminal/invoer.rs`, `tekst_bytes`): macOS duidt die aan met eigen codes (`U+F700` tot `U+F8FF`). Die gaan uit de tekst.
- **Muisberichten** (`terminal/invoer.rs`, `muis_bytes`, `sleep_bytes` en `wiel_bytes`): in de oude vorm staat elk getal plus 32 in één byte, dus een plek is hoogstens 223, en loslaten is knop 3. Knop 32 is een beweging met de linkerknop ingedrukt; het wieltje is knop 64 of 65.
- **Slepen langs elke regel** (`terminal/invoer.rs`, `sleep_bytes`): Gebo en OpenCode scrollen pas mee als de muis over de regels bij de rand kwam. Een snelle muis slaat die over, dus Jera stuurt elke regel ertussen.
- **Klikken zonder slepen** (`terminal/invoer.rs`, `vraagt_muis` en `vraagt_slepen`): htop vraagt alleen om klikken (1000), Gebo ook om slepen (1002). Daarom zijn het twee vragen.
- **⌘K** (`terminal.rs`, `on_command`): Jera wist alleen de geschiedenis. Het scherm maakt het programma zelf leeg met Ctrl+L, zodat het zich daarna opnieuw tekent.

## Gevolgen

- Een ander toetsenbord met letters onder Option vraagt een eigen uitzondering in `typt_met_option`.
- Haal de tussenliggende regels niet uit `sleep_bytes`: dan scrollen Gebo en OpenCode niet meer mee.
