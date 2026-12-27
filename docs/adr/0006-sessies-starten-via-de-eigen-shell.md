# Sessies starten via de eigen shell, met een regel na het commando

## Context

Een sessie moet hetzelfde doen als in een gewone terminal, met de functies en het PATH van de eigen shell. Jera moet daarna het sessiebestand bij de terminal kunnen vinden en weten hoe het programma stopte. Niet elke shell heeft dezelfde taal en vlaggen.

## Besluit

- **De eigen shell** (`terminal/shell.rs`, `opties`): een commando start via de eigen shell, zodat `claude` hetzelfde doet als in de terminal.
- **Een regel erna** (`terminal/shell.rs`, `aanroep`): een gewoon commando dat als laatste staat, voert een shell uit in plaats van zichzelf. Het programma heeft dan het pid van de shell; alleen met een functie `claude` in `.zshrc` bleef de shell de ouder. Met `exit $?` (fish: `exit $status`) erna blijft de shell altijd de ouder, en daar zoeken `status.rs` en `poorten.rs` het sessiebestand op. Die regel geeft ook door hoe het programma stopte.
- **Een onbekende shell als terminal** (`terminal/shell.rs`, `aanroep`): die start zonder vlaggen, want in een terminal is hij vanzelf interactief.
- **Een onbekende shell met een commando** (`terminal/shell.rs`, `aanroep`): nu, tcsh, xonsh en andere hebben een eigen taal of andere vlaggen. Dan gebruikt Jera zsh, die elke Mac heeft.
- **Fish** (`terminal/shell.rs`, `aanroep`): een script van Jera is voor sh geschreven en gaat naar `/bin/sh`. Een programma start fish zelf, met zijn functies.
- **De taal** (`terminal/shell.rs`, `opties`): een app uit Finder heeft geen taal, en dan toont `ls` een vraagteken voor elke é. Staat er geen `LC_ALL`, `LC_CTYPE` of `LANG`, dan zet Jera `LC_CTYPE` op `UTF-8`.

## Gevolgen

- Haal de regel na het commando niet weg: dan vindt Jera de status en poorten van een sessie niet meer.
- Een script van Jera dat niet met `if`, `while`, `for` of `trap` begint, herkent `aanroep` in fish niet als script.
