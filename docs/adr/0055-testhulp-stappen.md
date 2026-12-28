# De stappen en variabelen van de testhulp

## Context

Met `--features schermafdruk` maakt Jera beelden van zijn vensters en speelt hij invoer na. De variabelen en de stappen vormen een kleine taal die de scripts in `app/proef/` gebruiken. Dit is de beschrijving van dat formaat; de stappen met `@` staan bij `Jera::test_stap` in `venster/teststappen.rs`.

## Besluit

- **`JERA_SHOT`, `JERA_TYPE`** (`testhulp.rs`, `start`):
  - `JERA_SHOT=pad` bewaart elke seconde het venster als afbeelding.
  - `JERA_TYPE='stap|stap'` doet de stappen een voor een, hoogstens één per seconde, vanaf acht seconden. Een gewone stap wordt getypt in de gekozen sessie. Daarin staat `\r` voor Enter en `\e` voor Escape.
  - Met `JERA_FILM` loopt in plaats hiervan `film`.

  | Stap | Wat |
  |---|---|
  | `@stap` | gaat naar `Jera::test_stap` |
  | `muis x y` | zet de muis op die plek in het venster, in punten |
  | `klik x y` | klikt daar |
  | `rechts x y` | opent daar het menu |
  | `toets x` | drukt die toets in zoals het toetsenbord en laat hem los |
  | `elders x` | doet dat in het andere venster dat het laatst openging |
  | `actie jera::Sneltoetsen` | doet wat dat onderdeel van het menu doet |
  | `code n`, `code n option` | geeft toets n van het toetsenbord (14 is e) aan macOS, zodat ook dode toetsen en invoermethodes meedoen |
  | `sleep x y x y` | sleept van de ene plek naar de andere |
  | `rol x y dy` | scrolt op die plek dy punten, naar beneden is negatief |
  | `drop x y pad` | zet dat bestand daar neer zoals vanuit Finder |
  | `boven x y pad` | sleept het daarheen zonder los te laten |
  | `tekst pad` | bewaart alle regels van de gekozen terminal, ook de geschiedenis |
  | `grootte 900x700` | zet het venster op die maat |
  | `boom pad` | bewaart wat een schermlezer van het venster ziet |
- **Maat van het venster** (`testhulp.rs`, `start`; `main.rs`, `venster_opties`): `JERA_START=900x700` opent het venster op die maat. `JERA_GROOTTE=900x700|1300x800` zet het venster na het typen op die maten, 30 ms na elkaar, zoals bij slepen aan de rand. `JERA_GROOTTE_NA=seconden` zegt wanneer, standaard 8.
- **Opname met `JERA_FILM`** (`testhulp.rs`, `film`, `Opname`): `JERA_FILM=map` neemt elk venster op een vaste klok op, voor `proef/film/`.
  - Het draaiboek staat in het bestand `draaiboek` in die map: per regel het aantal seconden na de start en een stap.
  - `naar x y duur` beweegt de muis, `neer` en `op` zijn de knop, `typ tekst` typt in de gekozen sessie en `einde` stopt Jera. `toets x` en `@stap` werken als in `start`, maar `toets` stuurt hier het loslaten van de toets niet mee.
  - Per venster komt er een bestand `n.beelden`, met per beeld de tijd (f64), dan zes keer een u32 (x, y, breed, hoog, venster breed, venster hoog: het vak dat veranderde en de maat van het venster), en de pixels van dat vak. De getallen zijn little-endian.
  - In `verloop` staan de muis en de stappen met hun tijd.
- **Einde en gemiste beelden** (`testhulp.rs`, `film`): `einde` stopt met `exit`, zonder de vraag over sessies die nog bezig zijn. Is een beeld te laat, dan slaat de opname het over; de tijd staat bij elk beeld.
- **Het venster Documenten** (`documenten.rs`, `schermafdruk`): `JERA_DOC_SHOT=pad` bewaart elke seconde dit venster als afbeelding; zonder deze variabele doen de volgende niets. `JERA_DOC_TAB=n` kiest na drie seconden tab n. `JERA_DOC_SCROLL=y` scrolt daarna zoveel punten omlaag. `JERA_DOC_TYP=tekst` zet dan de tab op bewerken en typt de tekst. `JERA_DOC_BEWAAR` bewaart na zes seconden. `JERA_DOC_TOETS=toets|toets` drukt een toets per seconde, vanaf de vijfde.
- **Wat een schermlezer ziet** (`toegankelijk.rs`, `bewaar_boom`): bewaart elke seconde de boom van een venster als json op de plek in een variabele. Voor Documenten is dat `JERA_DOC_BOOM`, voor Sneltoetsen `JERA_SHOT_BOOM_SNELTOETSEN`. Jera vraagt het eerst zelf aan de eigen vensters, want zonder schermlezer maakt GPUI die boom niet.
- **De stappen met `@`** (`venster/teststappen.rs`, `Jera::test_stap`): in `JERA_TYPE` staat er een `@` voor.

  | Stap | Wat |
  |---|---|
  | `kies N` | kiest sessie N van de tab |
  | `tab N` | kiest tab N |
  | `sessies`, `bestanden` | kiest de stand van de linkerkolom |
  | `klik pad` | klikt in de bestandsboom op dat pad, vanaf de hoofdmap |
  | `zed`, `kleur` | kiest de iconen zoals het menu |
  | `nl`, `en` | kiest de taal |
  | `oud` | klapt het blok oud open of dicht |
  | `dag D` | klapt die dag in het blok oud open of dicht |
  | `hervat N` | hervat de oude sessie op plek N |
  | `git` | klapt het git-paneel open of dicht |
  | `commit` | opent in het git-paneel de commit view |
  | `paneel stap` | doet in het git-paneel een stap uit `GitPaneel::test_paneel` |
  | `poorten` | klapt de lade met poorten open of dicht |
  | `menu pad` | opent het menu van dat pad |
  | `keuze woord` | kiest in dat menu: `soorten` opent de lijst naast nieuw en `pad` die naast pad kopiëren, `nieuw` en `map` maken een bestand of een map, `volledig` en `vanaf` kopiëren het pad, en verder `kopieer`, `plak` en `hernoem`; een ander woord is de prullenmand |
  | `naam tekst` | typt die naam in het veld en drukt op Enter |
  | `openen` | opent het scherm Openen |
  | `nieuw` | opent het met het naamveld |
  | `zoek tekst` | typt daar in het veld |
  | `github` | toont daar de repo's van GitHub |
  | `map pad` | kiest die map zoals Openen |
  | `agents` | klapt de agents van de gekozen sessie open of dicht |
  | `sessiemenu`, `sessiemenu N` | opent het menu van de gekozen sessie of van sessie N |
  | `plusmenu` | opent het menu van de + van de hoofdmap |
  | `terminal` | start een gewone terminal in de actieve tab |
  | `ernaast N` | opent sessie N in de tweede terminal |
  | `uitbeeld` | sluit de gekozen terminal |
  | `thuis` | klikt op de vaste tab van de Jera-sessie |
  | `sluit` | sluit de actieve tab, of vraagt dat eerst |
  | `sluitvenster` | sluit het venster zoals het rode knopje |
  | `stop` | stopt Jera zoals het menu |
  | `laptop`, `terug` | brengt de gekozen sessie naar de laptop of haalt haar terug |
  | `overnemen N` | neemt sessie N van buiten over |
  | `render adres [sleutel]` | leest een nagemaakte API van Render op dat adres |
  | `sleutel` | opent het venster voor de sleutel |
  | `sleutel tekst` | vult hem daar in en bewaart hem |
  | `sleutel weg` | verwijdert hem |
  | `voor`, `achter` | doet alsof Jera wel of niet vooraan staat |
  | `melding` | klikt op de eerste melding |
  | `meldingen uit`, `meldingen klaar` | kiest waarvoor er een melding komt |
  | `doe claude`, `doe login`, `doe git` | klikt op de knop in de lijst van de eerste start |
  | `staat woord` | print wat Jera weet, met dat woord ervoor, zie `test_staat` |
  | `opnieuw woord` | drukt op Enter en print die staat anderhalve seconde later |
  | `stil` | doet alsof macOS om minder beweging vraagt |
  | `kaartje pad pad` | toont het kaartje met die paden, zonder het klembord aan te raken |
  | `update stap` | toont een staat van de updater, zie `test_stap` in `update/regel.rs` |
  | `wacht` | doet niets en duurt een stap, net als elke stap die hier niet staat |
- **Bestanden in `~/.proef/`** (`openen.rs`, `kies_plek`, `gh_er`): een proef kan de mapkeuze van macOS niet bedienen, daarom staat de gekozen map in `~/.proef/plek`. Met `~/.proef/zonder-gh` doet Jera alsof `gh` ontbreekt, voor een proef op een Mac die het wel heeft.

## Gevolgen

- Een andere naam of volgorde breekt de scripts in `app/proef/`.
- Het formaat van `n.beelden` en `verloop` wordt gelezen bij het maken van de film.
- Een nieuwe stap hoort in deze lijst.
