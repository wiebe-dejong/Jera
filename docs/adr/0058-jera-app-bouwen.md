# Jera.app bouwen en ondertekenen

## Context

`app/bundel.sh` maakt van een build een Jera.app. macOS onthoudt toestemmingen per app-id en certificaat, en stelt eigen eisen aan het icoon, de rechten en de laagste versie.

## Besluit

- **Kiezen hoe er ondertekend wordt** (`bundel.sh`): `JERA_ONDERTEKEN=<identiteit>` ondertekent daarmee, `-` is ad hoc. Zonder die variabele neemt het script het certificaat `Jera` uit de sleutelhanger, en als dat er niet is ad hoc. `JERA_NOTARIS=<profiel>` laat Apple de app nakijken met dat profiel van `notarytool store-credentials` en vraagt een Developer ID in `JERA_ONDERTEKEN`. `JERA_BIN=<build>` neemt die build in plaats van er een te maken.
- **Een vast certificaat** (`bundel.sh`): dan houdt macOS de toestemmingen vast over updates heen. Daarom blijft ook `CFBundleIdentifier` altijd `local.jera`: aan dat id en het certificaat hangen de toestemmingen.
- **Geen paden van deze Mac in de binary** (`bundel.sh`): `--remap-path-prefix` gaat via `--config`, zodat de rustflags uit een `config.toml` blijven gelden. `RUSTFLAGS` gaat in cargo daarboven, dus staat die er, dan komt de vlag daarbij.
- **Naast het doel bouwen** (`bundel.sh`): de app die er staat blijft staan tot de nieuwe af is.
- **Een vol vierkant als icoon** (`bundel.sh`, `iconen/dock-vol.png`): macOS geeft het zelf de hoeken en de rand. Met een kleurenpalet of eigen hoeken komt het in een grijs kader, dus het is een png in RGB.
- **`strip -S`** (`bundel.sh`): waar de losse onderdelen van de build stonden gaat eruit, de namen van functies blijven voor een crashverslag.
- **`LSMinimumSystemVersion` is 12.0** (`bundel.sh`): gpui bouwt zijn Metal-shaders voor macOS 12 (`build.rs` van `gpui-pre-apple`).
- **De teksten voor microfoon en Apple Events** (`bundel.sh`): zonder deze teksten weigert macOS het aan elk programma in de terminal, zonder het te vragen.
- **De rechten bij notariseren** (`bundel.sh`): met de hardened runtime mag een programma in de terminal alleen wat in `rechten.plist` staat.
- **De status van `notarytool` lezen** (`bundel.sh`): `notarytool` stopt ook netjes als Apple de app afkeurt, dus het script zoekt `status: Accepted`.
- **`lsregister` alleen voor `/Applications`** (`bundel.sh`): alleen die Jera is de app die macOS moet kennen.

## Gevolgen

- Een ander app-id of certificaat kost iedereen zijn toestemmingen.
- Een nieuwe versie van gpui kan een hogere macOS vragen; dan verandert `LSMinimumSystemVersion` mee.
