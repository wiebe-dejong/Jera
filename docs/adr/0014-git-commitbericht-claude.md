# Claude schrijft het commitbericht zonder geheimen en buiten de repo

## Context

Voor een voorstel gaat de diff van de gekozen bestanden naar `claude -p`. Daar kunnen geheimen in staan, en een gewone start van Claude Code maakt een sessie bij het project.

## Besluit

- **Wat meegaat** (`git/bericht.rs`, `vraag` en `geheim`): alleen bestanden met een vinkje, en nooit de inhoud van een bestand dat op een geheim lijkt. Daarvan gaat alleen de naam mee. Liever een bestand te veel als geheim dan een te weinig.
- **Geen textconv** (`git/bericht.rs`, `vraag`): `--no-textconv`, want dat kan een versleuteld bestand leesbaar maken.
- **Tokens in gewone code** (`git/bericht.rs`, `vraag`): de diff gaat door `logboek::schoon`, zodat ook een token midden in gewone code niet meegaat.
- **Buiten de repo** (`git/bericht.rs`, `bericht`): Claude draait in de tijdelijke map, zodat er geen sessie bij dit project bijkomt.
- **Kaal gestart** (`git/bericht.rs`, `bericht`): zonder tools, MCP, skills en instellingen, en met een korte systeemprompt. Dat scheelt de helft.
- **Fout zonder uitvoer** (`git/bericht.rs`, `bericht`): bij een fout gaat wat Claude schreef niet mee. Dat kan uit de diff komen, en deze fout gaat naar het logboek.
- **Niet vanzelf na een lokale sessie** (`gebo.rs`, `werkte_lokaal`): stond in Gebo het internet uit in een sessie in deze map, erboven of erin, dan gaat er niets vanzelf naar Claude. Dat geldt ook als het internet daar weer aan staat, en tot die sessie weg is: Jera weet niet welke wijziging van welke sessie is. Kan Jera de database van Gebo niet lezen, dan telt de map als lokaal. De knop `Bericht van Claude` blijft, want dan kies ik er zelf voor.
- **Even wachten** (`gitpaneel/commit.rs`, `WACHT`, 800 ms): Claude begint pas zo lang na het openen of het laatste vinkje, zodat er tijd is om het niet te doen.

## Gevolgen

- Een nieuwe optie bij `git diff` of `claude` mag geen inhoud van een geheim bestand laten zien.
- De lijst in `geheim` mag langer worden, niet korter zonder reden.
