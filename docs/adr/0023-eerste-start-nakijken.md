# Wanneer Jera opnieuw kijkt wat er ontbreekt

## Context

De lijst van de eerste start kijkt zelf of iets klaar is. Steeds alles nakijken start programma's, en tijdens een installatie klopt het antwoord nog niet.

## Besluit

- **Soms toch alles** (`venster/eerste_start.rs`, `ALLES`): ook als er niets ontbreekt kijkt Jera elke 300 seconden alles na, want een programma kan ergens staan waar het PATH eerst niet kwam.
- **Niet tijdens een installatie** (`venster/eerste_start.rs`, `volg_start`): een installatie die loopt, is halverwege nog niet klaar. Jera kijkt pas als het commando af is.
- **Git installeren** (`venster/eerste_start.rs`, `Stap::commando`): `xcode-select --install` opent het venster van macOS dat de Command Line Tools installeert. De installatie loopt dus buiten de terminal van Jera.

## Gevolgen

- Bij git zegt het einde van het commando niet dat git er is.
- De snelle controle (`klaar::vluchtig`) vervangt de volledige niet.
