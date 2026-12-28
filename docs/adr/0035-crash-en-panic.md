# Een crash laat een spoor achter zonder inhoud van de terminal

## Context

Jera moet na een onverwachte stop kunnen zeggen dat het misging, ook als dat buiten Rust gebeurde en er dus geen panic was. Het verslag mag geen tekst uit een terminal bevatten.

## Besluit

- **Een markering zolang Jera draait** (`crash.rs`, `begin` en `einde`): een panic komt met de namen van de functies in het logboek en in `crash.txt`. Daarnaast staat er een markering (`loopt.json`) die bij netjes stoppen weggaat. Staat ze er bij de start nog, dan stopte Jera onverwacht, ook als dat buiten Rust gebeurde.
- **Een herstart van de Mac telt niet** (`crash.rs`, `vorige`): is de Mac sindsdien opnieuw gestart, dan zette macOS of de stroom Jera uit. Dat is geen crash.
- **Pid en begin** (`crash.rs`, `begin` en `vorige`): macOS geeft een pid later aan een ander proces. Daarom staat in de markering ook wanneer Jera begon, en draait de vorige Jera alleen nog als pid en begin allebei kloppen. Dat kan alleen als het slot van `enkel.rs` niet te krijgen was.
- **Een markering zonder begin** (`crash.rs`, `vorige`): die is van een oudere versie en telt als een crash, want het slot sluit een andere Jera al uit.
- **`sysctlbyname`** (`crash.rs`, `sysctl`): de aanroep is veilig omdat `lang` de grootte van `tekst` is en macOS er niet meer in schrijft dan dat.
- **Geen tekst uit een panic** (`crash.rs`, `zonder_inhoud`): een panic over tekst of over een vergelijking noemt de tekst zelf, en die kan uit een terminal komen. Dat deel wordt `***`.
- **Geen tijd in de logregel** (`crash.rs`, `vang`): de tijd staat al voor de regel. Stond ze ook in de tekst, dan telde een panic die steeds terugkomt elke keer als nieuw.
- **Lengte van een naam** (`crash.rs`, `MAX_NAAM`): de naam van een functie wordt afgekapt, want een generiek type kan er honderden tekens van maken.
- **Werk op de achtergrond** (`crash.rs`, `veilig`): werk op de `background_executor` van GPUI gaat door `veilig`, want een panic daar stopt anders heel Jera.

## Gevolgen

- Nieuw werk op de `background_executor` moet ook door `crash::veilig`.
- Verandert Rust de tekst van zijn panics, controleer dan de merken in `zonder_inhoud`.
