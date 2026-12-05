# Stijl Jera andere computer

Bord: https://claude.ai/artifact/Ss5p5AJVHJ4Zgab5GUPYXB
Bron: `keuzebord.html` hiernaast. Gaat over hoe een andere computer (de always on laptop, `macbook-pro-2` op Tailscale) in het venster van Jera staat. De bouwkeuze staat in `research/andere-computer.md`: Jera draait daar zonder venster en Jera hier praat ermee.

## Stand na ronde 1

Open 5 · deels 0 · later 0 · vast 0. Niets gebouwd.

## Vast zonder bord

- Al gekozen in `SPEC.md` en blijft: de kernel-tab, één tab per repo, het statusicoon van de slechtste sessie voor de naam, de statusbalk met poorten, het scherm Openen.
- Geen verbinding gebruikt het streepje in `mute`, zoals idle: geen nieuw icoon.

## 01 Plek van de computer

| | A Kernel-tab per computer | B Groep per computer (voorstel) | C Wisselaar |
|---|---|---|---|
| Titelbalk | twee kernel-tabs links, projecttabs door elkaar | deze Mac: kernel, tabs, + map; daarna `macbook-pro-2`: eigen kernel-tab, tabs, + map | één kernel-tab met de naam van de computer en ▾ |
| Herkennen | computernaam klein in elke tab | de groep | de naam in de kernel-tab |
| Andere computer | altijd in beeld | altijd in beeld | alleen zijn slechtste status in de kernel-tab |
| Nadeel | het blok links is breder dan 290 px | titelbalk vol bij veel tabs | wat de always on laptop doet, zie je niet in één blik |

## 02 Verbinding weg

| | A Laatste beeld, gedempt (voorstel) | B Leeg met knop | C Groep klapt in |
|---|---|---|---|
| Tabs en sessies | blijven, streepje in `mute` | blijven, streepje in `mute` | weg, alleen de kernel-tab gedempt |
| Terminal | laatste beeld gedempt, regel `Geen verbinding met macbook-pro-2. Staat hij aan?` | lege staat met `opnieuw verbinden` | venster gaat naar een tab op deze Mac |
| Terug | vanzelf | knop | vanzelf |

## 03 Een map openen

| | A Schakelaar in Openen | B Eén lijst | C + map per groep (voorstel) |
|---|---|---|---|
| Waar | elke + map, bovenaan `deze mac · macbook-pro-2` | elke + map | de + map in de groep van die computer |
| Lijst | recente mappen van de gekozen computer | alle computers, tweede regel `macbook-pro-2 · pad` | alleen die computer |

Voor alle drie: `open` toont op een andere computer zijn eigen mapboom, geen mapkeuze van macOS. Computer toevoegen in de menubalk, Jera › Computers, met de naam op Tailscale (ingevuld door Claude, niet getekend).

## 04 Poorten op de andere computer

| | A Dezelfde poort (voorstel) | B Via Tailscale | C Op verzoek |
|---|---|---|---|
| openen | localhost hier, Jera stuurt door | `http://macbook-pro-2:poort` | eerst `doorsturen`, dan `openen` |
| Bezet hier | volgende vrije, `3000 → 3001` in `mute` | n.v.t. | idem A |
| Server op 127.0.0.1 | werkt | geen openen | werkt |

## 05 Sessie die Jera niet startte

De hoofdsessie van Hidde (`hidde-harness-66`) draait in tmux, gestart door launchd (`nl.hiddenharvest.hidde-start`), dat hem binnen 5 minuten opnieuw start als hij weg is.

| | A Overnemen (SPEC) | B Meekijken in tmux (voorstel) | C Alleen status |
|---|---|---|---|
| Regel | status en `overnemen` | status en `tmux` in `mute` | status |
| Terminal | niet te zien | `tmux attach` in Jera: zelfde sessie, typen kan | geen |
| Gevolg | launchd start er een tweede | sessie blijft in tmux | werken via pagina of notch |

B wijkt af van het SPEC-besluit "Overnemen"; gekozen, dan komt het daar bij.
