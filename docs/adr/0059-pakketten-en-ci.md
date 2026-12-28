# Pakketten, licenties en CI

## Context

Een paar pakketten en instellingen staan er om een reden die `Cargo.toml` en de workflows zelf niet laten zien.

## Besluit

- **`polling`** (`Cargo.toml`): levert de typen waarmee `alacritty_terminal` de pty volgt; nodig voor de eigen lezer van de terminal.
- **`ureq`** (`Cargo.toml`): dezelfde versie als die van `self_update`.
- **`collapsible_if` en `collapsible_match` staan uit** (`Cargo.toml`): een geneste `if` leest hier vaak beter dan een lange keten.
- **Geen debuginfo en geen incrementele build in CI** (`ci.yml`): zonder `CARGO_PROFILE_DEV_DEBUG: 0` en `CARGO_INCREMENTAL: 0` is `target` te groot voor de cache.
- **Eén keer CI per push** (`ci.yml`): een push draait alleen op `main`, een andere branch via zijn pull request. Anders draaide een branch met een pull request alles twee keer, en de macOS-machines van GitHub zijn schaars. Een branch zonder pull request krijgt dus geen CI.
- **De volledige git-geschiedenis in CI** (`ci.yml`): `test-updaten.sh` bouwt de updater van 0.5.10.
- **De proeven met een venster apart** (`venster.yml`): `lege-mac.sh` en `test-sessies.sh` openen een echt venster en hangen aan tijden, dus ze draaien elke nacht en met de hand, en houden een push of release niet op.
- **De cache alleen lezen** (`venster.yml`): die is van `ci.yml`. Zou deze workflow hem als eerste vullen, dan mist er `zipsign` in.
- **`cargo` eerst uit het PATH** (`bundel.sh`, `licenties.sh`, `proef/test-hulp.sh`): op de Mac van GitHub staat `cargo` niet in `~/.cargo/bin`. Staat hij niet in het PATH, dan geldt `~/.cargo/bin/cargo`.
- **Pakketten zonder licentietekst** (`licenties.sh`): die krijgen de standaardtekst van een licentie die het pakket aanbiedt.
- **Lucide en Catppuccin** (`licenties.sh`): hun licenties staan onder elkaar in één bestand.

## Gevolgen

- Gaat `self_update` naar een andere `ureq`, dan gaat `ureq` in `Cargo.toml` mee.
