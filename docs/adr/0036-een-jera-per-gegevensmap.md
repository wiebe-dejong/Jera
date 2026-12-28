# Er draait één Jera per gegevensmap

## Context

Twee Jera's op dezelfde gegevensmap zouden allebei dezelfde gesprekken hervatten en elkaars `sessies.json` overschrijven. Een Jera kan ook omvallen, en de updater vervangt het proces terwijl het draait.

## Besluit

- **Een slot dat macOS vrijgeeft** (`enkel.rs`, `neem`): de eerste Jera houdt `jera.slot` vast zolang hij draait. Stopt hij, ook met een crash, dan geeft macOS het slot vrij. Een tweede geeft zijn mappen via `jera.sock` aan de eerste en stopt.
- **Slot en socket worden niet geërfd** (`enkel.rs`, `Enkel`): Rust geeft geen van beide door aan een programma dat Jera start. Zo komt het slot vrij als de eerste stopt, ook als er nog een programma van hem draait. Ook de nieuwe versie waarmee de updater het proces vervangt krijgt ze niet; die neemt het slot opnieuw. Kan de map geen slot of socket aan, dan start Jera gewoon.
- **Wachten op antwoord** (`enkel.rs`, `WACHT`): een tweede Jera wacht 15 seconden, want de eerste kan nog aan het starten zijn.
- **Opnieuw proberen** (`enkel.rs`, `neem_binnen`): is het slot bezet maar komt er geen antwoord, dan stopt de eerste net of begint hij net. Daarom probeert de tweede het slot en de socket steeds opnieuw.
- **Pas stoppen na antwoord** (`enkel.rs`, `Vraag::gedaan`): de tweede stopt pas als hij dit antwoord krijgt. Zonder antwoord probeert hij het opnieuw.
- **Alleen met het slot aan de socket komen** (`enkel.rs`, `neem_binnen`): zonder slot kan de socket van een andere Jera zijn, dus dan blijft Jera ervan af. Met het slot verwijdert hij de oude eerst, want een Jera die omviel liet zijn socket staan.
- **Lengte van het pad** (`enkel.rs`, `proefmap` in de tests): een pad naar een socket mag hoogstens 104 tekens hebben, dus proefmappen krijgen een korte naam.

## Gevolgen

- Geef het slot of de socket nooit door aan een kindproces.
- Haal `jera.sock` nooit weg zonder het slot te hebben.
- Wie een `Vraag` afhandelt, moet `gedaan` aanroepen.
