# De updater vertrouwt alleen een pakket dat hij zelf controleerde

## Context

Een update komt van internet en wordt zonder vraag klaargezet. De controle moet dus kloppen, en de updater mag niet blijven hangen of steeds meldingen geven als het netwerk of de schijf niet meewerkt.

## Besluit

- **Wanneer een pakket klaarstaat** (`update.rs`, `haal`): pas als het controlegetal en de handtekening kloppen en de build op deze Mac draait. Daarna pas komt de versie in `stand.klaar`.
- **De naam telt mee** (`update.rs`, `haal`, `verify_archive`): de naam van het pakket zit in de handtekening en `haal` weigert een pakket met een andere naam. Zo kan een ouder, geldig ondertekend pakket zich niet voordoen als de nieuwe versie.
- **`releases/latest`** (`update.rs`, `kijk`): Jera vraagt de nieuwste release op `releases/latest`, waar ook het installatiescript vandaan komt. De lijst met alle releases loopt bij GitHub soms minuten achter.
- **Installatiepad** (`update.rs`, `updater`): `bundle_install_path` is altijd ingevuld, ook waar `haal` later de echte plek noemt. Zonder dat pad vraagt `self_update` om een app om deze build heen.
- **Wachten op de klok** (`update.rs`, `volg`): de updater wacht in stukken van hoogstens 60 seconden en kijkt steeds op de klok, want in de slaapstand telt een lange wachttijd niet door.
- **Geen internet** (`update.rs`, `kijk`): zonder internet is er niets te melden, tenzij ik er net om vroeg. Wel komt het in het logboek.
- **Fouten van de start** (`update.rs`, `volg`): wat er bij de start misging blijft in beeld tot ik opnieuw kies of tot de volgende keer. Daarom wacht `volg` dan eerst een hele ronde (`ELKE`).
- **`Ophalen` blijft niet hangen** (`update.rs`, `volg`): na elke ronde wordt een staat die nog op `Ophalen` staat `Mislukt`. Dat dekt ook een panic en een andere Jera die al ophaalt.
- **Oorzaak van een fout** (`update.rs`, `waarom`, `kijk`): een verbinding die halverwege wegvalt komt ook als leesfout (`Error::Io`) binnen, dus die telt als `Verbinding`. Is er na een mislukking minder dan een kwart van `RUIMTE` vrij, dan meldt Jera een volle schijf, want een andere fout kan daar het gevolg van zijn.
- **Notities na de eerste updater** (`update.rs`, `zoek_nieuws`): een Jera van voor deze updater onthield niet welke notities gezien zijn. Aan `sessies.json`, `instellingen.json` of `recent.json` is te zien dat hij er was; dan toont Jera de notities van de huidige versie, en bij een nieuwe installatie niets.
- **Variabelen voor de proef** (`update.rs`, `proef`): alleen met `--features updateproef`. `JERA_UPDATE_BRON` is het adres en `JERA_UPDATE_SLEUTEL` het bestand met de publieke sleutel. `JERA_PROEF_STUK=versie` laat die versie omvallen voor er een venster is. `JERA_PROEF_KIJK=1` kijkt één keer, noemt de versie en de staat, en stopt.

## Gevolgen

- Een nieuwe manier van ophalen moet het controlegetal, de handtekening, de naam en de proefstart houden.
- `app/uitbrengen.sh` moet de naam in de handtekening blijven opnemen.
- `app/proef/test-updaten.sh` rekent op de vier variabelen.
