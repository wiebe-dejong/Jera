# De updater wisselt de app voor het venster opent en kan altijd terug

## Context

Jera vervangt zijn eigen Jera.app. Gaat dat halverwege mis of start de nieuwe versie niet, dan moet er toch een werkende app staan. De volgorde van de stappen in `update.rs` is daarop gebouwd.

## Besluit

- **Verloop** (`update.rs`, `bij_start`, `plaats`, `zet_terug`): Jera haalt op de achtergrond de nieuwste release bij GitHub, controleert die en zet het pakket klaar in `update/` in de gegevensmap. Bij de volgende start, voor het venster opent, wisselt Jera.app in één keer met de nieuwe. De oude blijft ernaast staan in `.Jera-update` en komt terug als de nieuwe niet tot een venster komt. Plaatsen gebeurt bij de start omdat er dan nog geen sessie is die een herstart kan breken.
- **Een fout houdt de start niet tegen** (`update.rs`, `bij_start`): `voor_het_venster` draait in `catch_unwind`, want ook een panic in de updater mag de start niet tegenhouden.
- **Zelfde volume** (`update.rs`, `naast`): de map `.Jera-update` staat naast de app, dus op hetzelfde volume. Daar staan de nieuwe en de vorige versie.
- **Opnieuw controleren** (`update.rs`, `plaats`): bij het plaatsen controleert Jera de handtekening en de versie nog een keer, ook al gebeurde dat al bij het ophalen. Tot de wissel blijft de app staan zoals hij is.
- **Nieuwe versie op de plek van de reserve** (`update.rs`, `plaats`): de nieuwe app gaat eerst naar `vorige`, de plek van de reserve. Zo zet één wissel meteen de oude app op die plek.
- **Eerst de stand, dan de wissel** (`update.rs`, `plaats`): `stand.proef` staat op schijf voordat de wissel begint. Zonder die stand kan Jera straks niet terug, dus als het bewaren mislukt gaat de wissel niet door. Mislukt de wissel, dan zet Jera de stand terug.
- **Wisselen in één keer** (`update.rs`, `wissel`, `wissel_in_stappen`): `renamex_np` met `RENAME_SWAP` verwisselt de twee mappen in één keer. Kan het volume dat niet, dan gaat het in twee stappen: de app opzij en de nieuwe erin, met herstel als dat tweede mislukt.
- **Tijd voor de eerste start** (`update.rs`, `START`, `noemt_versie`): een nieuwe build krijgt 30 seconden om zijn versie te noemen, want de eerste keer kijkt macOS hem na.
- **Meteen afsluiten telt als goed** (`update.rs`, `venster_open`): ook bij het afsluiten markeert `goed` de versie als goed. Wie Jera meteen weer afsluit, had ook een venster.
- **Eén schrijver tegelijk** (`update.rs`, `wijzig`, `slot`): het venster en de achtergrond veranderen allebei `stand.json`, dus lezen en schrijven gebeurt samen onder een `Mutex`. Tussen processen zorgt het bestand `update/slot` ervoor dat maar één Jera ophaalt of plaatst; dat slot gaat vanzelf open als Jera stopt.
- **Herstarten vanuit de app** (`update.rs`, `herstart`): een Jera met `JERA_GEGEVENS` start het programma in de app rechtstreeks en niet met `open`, want `open` geeft de omgeving niet door en dan raakt hij zijn eigen gegevensmap kwijt. Daarna stopt Jera met `stop_echt`: naar wat er nog liep is dan al gevraagd.
- **Veiligheid van de systeemaanroepen** (`update.rs`, `wissel`, `kan_vervangen`, `vrij`): `renamex_np`, `access` en `statfs` krijgen geldige paden die met een nul eindigen (`CString`). De `MaybeUninit` in `vrij` wordt alleen gelezen als `statfs` nul teruggaf en hem dus vulde.

## Gevolgen

- De volgorde controleren, uitpakken, reserve vullen, stand bewaren, wisselen ligt vast.
- De app en `.Jera-update` moeten op hetzelfde volume blijven.
- `--version` moet blijven werken zonder venster en alleen de versie printen; `noemt_versie` rekent erop.
