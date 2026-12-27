# Het hoofdvenster vangt op wat GPUI en macOS niet doorgeven

## Context

Rond Jera ligt een hoofdvenster (`Hoofd`) met meldingen en updatenotities. Acties uit de menubalk, de instelling Verminder beweging en vensters die nog bezig zijn, gedragen zich daar anders dan je uit de code zou verwachten.

## Besluit

- **Verminder beweging** (`melden.rs`, `Hoofd::new`): macOS zegt het niet als deze instelling wisselt. Jera leest haar opnieuw als het venster weer actief wordt.
- **Uitstellen met `defer`** (`melden.rs`, `Hoofd::new`): bij de actie Wat is nieuw kan het venster zelf nog bezig zijn met die actie, dus Jera past het pas daarna aan.
- **Een vraag ligt boven de notities** (`melden.rs`, `Hoofd::render`): de notities staan eerst in de boom, zodat een vraag van Jera erbovenop komt. Onder een vraag zijn ze niet te zien, dus dan opent Jera ze niet.
- **Menu-actie wordt toets** (`melden.rs`, `als_toets`): uit de menubalk komt een actie, en de terminal luistert naar toetsen. Een actie die geen veld afhandelde gaat daarom als toets naar wat de focus heeft. Die toets kan dezelfde actie weer oproepen; dan laat `BEZIG` haar gewoon doorgaan.

## Gevolgen

- Zonder `BEZIG` kan een actie zichzelf blijven oproepen.
- Verander de volgorde van de onderdelen in `Hoofd::render` niet zonder te kijken naar vragen en notities.
