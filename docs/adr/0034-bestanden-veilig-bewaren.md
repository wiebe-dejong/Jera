# Jera schrijft bestanden in één keer en gooit een kapot bestand niet weg

## Context

Een half geschreven of kapot bestand kan sessies en instellingen kosten. Sommige bestanden zijn een link, hebben eigen rechten of worden ook met de hand bewerkt.

## Besluit

- **Eerst ernaast, dan hernoemen** (`opslag.rs`, `schrijf`): zo staat er nooit een half bestand. Een kapot bestand gaat apart in plaats van weg.
- **Link, rechten en kenmerken blijven** (`opslag.rs`, `schrijf`): een link blijft een link, en de rechten en kenmerken van het bestand dat er stond blijven staan. Een bestand dat op slot staat, blijft zoals het is.
- **Eerst openen om te schrijven** (`opslag.rs`, `schrijf`): hernoemen vervangt ook een bestand waar de gebruiker niet in mag schrijven. Openen zegt of het mag.
- **Kenmerken zijn geen reden om te stoppen** (`opslag.rs`, `neem_kenmerken_over`): het gaat om de labels van Finder en andere kenmerken naast de inhoud. Lukt het overnemen niet, dan is er niets kwijt wat in het bestand staat.
- **`fcopyfile`** (`opslag.rs`, `neem_kenmerken_over`): de aanroep is veilig omdat het twee open bestanden zijn, en zonder stand mag het derde argument leeg zijn.
- **Een kapot bestand krijgt een andere naam** (`opslag.rs`, `lees_json`): anders overschrijft de volgende keer bewaren het. Van `sessies.json` komt dan de vorige versie terug; `instellingen.json` blijft staan.
- **Een lege lijst is geen goede vorige versie** (`opslag.rs`, `lees_json`): `sessies.json` zonder tabs vervangt `sessies.vorige.json` niet.
- **Een onleesbaar bestand blijft staan** (`opslag.rs`, `OP_SLOT` en `houd_dicht`): kan Jera een bestand niet lezen, dan is er niets mis met het bestand zelf en blijft het staan. Dat geldt ook als een kapot bestand niet apart kan. Tot een lezing wel lukt, schrijft Jera er niet overheen.
- **Een tikfout in de instellingen** (`opslag.rs`, `MET_DE_HAND`): `instellingen.json` bewerkt de gebruiker ook met de hand, en een tikfout is van even. Het bestand blijft dan staan en de laatste goede stand geldt. Pas als Jera er zelf overheen schrijft, gaat het kapotte bestand apart.
- **Een slot na een panic** (`opslag.rs`, `slot`): een slot moet ook na een panic in een andere thread nog open kunnen, daarom telt een vergiftigde `Mutex` niet als fout.
- **Nooit een oude stand over een nieuwe** (`opslag.rs`, `Straks`): wie schrijft, pakt de stand pas als de vorige klaar is. `zet` geeft waar als er nog iemand `schrijf` moet aanroepen; anders gaat de stand mee met die al klaarstond.

## Gevolgen

- Schrijf bestanden van Jera met `opslag::schrijf`, niet rechtstreeks.
- Pak de stand in `Straks::schrijf` niet voor het slot `schrijft`; dan kan een oude stand winnen.
