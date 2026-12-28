# Uitbrengen, installeren en verwijderen

## Context

Een release bereikt iedereen die Jera heeft via de updater, en nieuwe gebruikers via `curl … | sh`. Een fout in een van beide is achteraf niet terug te halen.

## Besluit

- **De sleutel van de updates** (`uitbrengen.sh`): de privésleutel staat in `~/.config/jera/update.key`, zijn publieke helft in `app/update.pub`. Zonder die sleutel neemt geen Jera die er al staat nog een update aan: bewaar er een kopie van.
- **Alleen met groene tests** (`uitbrengen.sh`): het script vraagt GitHub of de CI van precies deze commit geslaagd is, want een release is daarna niet meer terug te halen.
- **Mislukken voor de commit** (`uitbrengen.sh`): dan zet de `trap` het oude versienummer terug.
- **Geen release die ad hoc ondertekend is** (`uitbrengen.sh`): iedereen raakt dan de toestemmingen van macOS kwijt.
- **Installeren in een functie** (`installeer.sh`, `installeer`): de aanroep staat op de laatste regel, zodat een half opgehaald script niets doet.
- **De oude app komt terug** (`installeer.sh`, `ruim_op`): staat de oude app nog opzij als het script stopt, dan gaat die eerst terug.
- **Uitpakken naast het doel** (`installeer.sh`): dat is hetzelfde volume, dus wisselen is alleen een andere naam.
- **Antwoorden van `/dev/tty`** (`verwijder.sh`, `vraag`): de invoer is bij `curl … | sh` het script zelf, dus het antwoord komt van het toetsenbord.

## Gevolgen

- `installeer "$@"` blijft de laatste regel van `installeer.sh`.
- Een tijdelijke map buiten het doel maakt van wisselen een kopie die halverwege kan stoppen.
