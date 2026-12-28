# Pakketten, licenties en controles

## Context

Een paar pakketten en instellingen staan er om een reden die `Cargo.toml` en de scripts zelf niet laten zien.

## Besluit

- **`polling`** (`Cargo.toml`): levert de typen waarmee `alacritty_terminal` de pty volgt; nodig voor de eigen lezer van de terminal.
- **`ureq`** (`Cargo.toml`): dezelfde versie als die van `self_update`.
- **`collapsible_if` en `collapsible_match` staan uit** (`Cargo.toml`): een geneste `if` leest hier vaak beter dan een lange keten.
- **Controleren op de eigen Mac, geen CI op GitHub** (`controle.sh`): GitHub had vaak een kwartier lang geen vrije macOS-machine en brak de run dan af, zodat een release bleef liggen terwijl er niets mis was. `uitbrengen.sh` draait daarom zelf `controle.sh` en stopt als er iets niet slaagt. Een push of pull request wordt niet vanzelf gecontroleerd.
- **De proeven met een venster apart**: `lege-mac.sh` en `test-sessies.sh` openen een echt venster en hangen aan tijden, dus ze draaien met de hand en houden een release niet op.
- **`cargo` eerst uit het PATH** (`bundel.sh`, `licenties.sh`, `proef/test-hulp.sh`): niet elke Mac heeft `cargo` in `~/.cargo/bin`. Staat hij niet in het PATH, dan geldt `~/.cargo/bin/cargo`.
- **Pakketten zonder licentietekst** (`licenties.sh`): die krijgen de standaardtekst van een licentie die het pakket aanbiedt.
- **Lucide en Catppuccin** (`licenties.sh`): hun licenties staan onder elkaar in één bestand.

## Gevolgen

- Gaat `self_update` naar een andere `ureq`, dan gaat `ureq` in `Cargo.toml` mee.
