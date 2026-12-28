# Onderdelen

Wat elk onderdeel van het venster is en hoe het zich gedraagt. De kleuren en maten staan in `tokens.json`.

## Agents

De agents van een sessie, onder haar sessieregel: de subagents die bezig zijn en de teamleden.

**Status:** gekozen op 15 november 2026, ronde 5: één lijst zonder team en subagents apart, een subagent verdwijnt zodra hij klaar is, en wat een agent doet in een kaartje.

Geef per sessie haar agents, subagents en teamleden door elkaar, met hun naam en stand. Waar Jera dat leest, staat in `docs/onderzoek/agents.md`.

- Ze staan direct onder de sessieregel, ingesprongen tot onder de titel: `pad` plus `icoon` plus `gap`. Elke regel is `h-rij` hoog.
- Het pijltje rechts in de sessieregel klapt ze open en dicht. De gekozen sessie begint open. Dicht toont de sessieregel hoeveel er bezig zijn, zie Sessieregel.
- Ze staan in de volgorde van starten, zonder kopje voor het team of de subagents.
- Een subagent staat er alleen zolang hij bezig is. Klaar of gestopt verdwijnt hij meteen.
- Een teamlid blijft staan zolang hij in zijn team zit, ook als hij klaar is: hij kan weer aan het werk. Gestopt, uit het team, verdwijnt hij.
- Een agent toont zijn naam, of zonder naam zijn omschrijving.
- Een teamlid toont zijn naam in zijn kleur, `team-blue` tot `team-red`. Die kleur houdt hij ook als hij klaar is. Een subagent staat in `ink`.
- Voor de naam staat het statusicoon: bezig is het boogje in `ok`, klaar het vinkje in `ok`.
- Een te lange naam wordt afgekapt met een beletselteken.
- Onder de muis toont een agent na een halve seconde een kaartje: zijn opdracht in `ink`, en zolang hij bezig is daaronder in `mute` zijn laatste tool met het doel, zoals `Read agents.rs`. Het kaartje is hoogstens 360 px breed; een langere opdracht loopt door op de volgende regel.
- Een klik op een agent kiest zijn sessie, net als een klik op de sessieregel.

## Bestandsboom

De mappen en bestanden van het project in de linkerkolom.

**Status:** gekozen op 14 november 2026.

Geef de boom, welke mappen open staan en welk bestand gekozen is.

- De eerste regel is de hoofdmap, met in `mute` de map waar hij in staat (`~` voor de thuismap). De rest van de boom staat een niveau dieper.
- Elke regel is `h-rij` hoog. Een niveau dieper springt `inspring` in.
- Een map heeft een pijltje en een naam die op `/` eindigt, met rechts een plusteken om daar een sessie te starten.
- Links van de naam staat een icoon van `icoon` groot: standaard een zwartwit icoon bij de soort van het bestand, of een map, dicht of open, in `mute`. In de menubalk kan ik in plaats daarvan iconen in kleur kiezen: GitLab voor bestanden en Catppuccin voor mappen (mocha in donker, latte in licht). De iconen en hun licenties staan in `app/iconen/`.
- Een klik op een bestand opent het in Documenten, of in de app die macOS ervoor heeft als Documenten het niet toont. Wat iets kan starten, zoals een script of een app, staat daarna gekozen in Finder.
- Een map wordt pas gelezen als hij opengaat.

## CommitView

Wat er in het git-paneel staat zolang ik commit: de bestanden die nog niet gecommit zijn, het bericht en de knoppen.

**Status:** voorstel, 15 november 2026. Gebouwd in de app, nog niet gekozen.

Geef de branch, de bestanden die nog niet gecommit zijn met hun soort, en of de repo op GitHub staat.

- De view staat op de plek van de graaf en is even breed. Hij opent met een klik op het open bolletje van een branch of op `commit` in zijn menu.
- De kop is `h-rij` plus 8 px hoog, met een lijn in `line` eronder: de branch in vet, rechts het aantal bestanden in `mute` (`5 bestanden`, of `4 van 5 bestanden` als er een vinkje uit staat) en het kruis in `mute`, dat onder de muis `ink` wordt.
- Elk bestand is een regel van `h-rij`: het vinkje, de soort in `mute` (`M` gewijzigd, `A` nieuw, `D` verwijderd, `R` hernoemd), de naam in `ink` en de map in `mute`. Wat niet past, eindigt op `…`; de map wijkt eerst.
- Het vinkje is een vakje van `icoon` groot met een rand in `line-strong`, met het vinkje van net klaar erin, in `ink`. Bij het openen staan alle vinkjes aan. Een klik op de regel zet het aan of uit; de regel krijgt onder de muis het vlak `sel`. Zonder vinkje staat de naam in `mute`.
- Onderaan, boven een lijn in `line`: het veld voor het bericht, met een rand in `line-strong`, en rechts eronder de knoppen `commit` en `commit en push`, beide gewoon.
- Het veld is één regel hoog en groeit mee met het bericht, tot vijf regels. Het voorstel gaat over de bestanden met een vinkje en volgt de vinkjes, tot ik zelf typ.
- Boven het veld staat wat Claude doet, in `mute`: het boogje met `Claude schrijft` en een kruis dat hem stopt, daarna `bericht van Claude` met een kruis dat het weghaalt. Schrijft hij niet, dan staat er de knop `Bericht van Claude`. Of hij vanzelf begint staat in het menu Jera. Zonder Claude Code staat er niets.
- Kent git mijn naam of e-mail niet, dan staan daar twee velden voor, boven het bericht.
- Een bestand met een conflict heeft de soort `U`, in `bad`.
- Enter en ⌘Enter commit, Shift+Enter is een nieuwe regel, Escape of het kruis gaat terug naar de graaf.
- `commit en push` staat er alleen als de repo op GitHub staat en er niets te halen is.
- Kan een knop niets doen (geen vinkje aan, geen bericht, geen naam, of Jera is bezig), dan staat het woord in `mute` en verandert hij niet onder de muis.
- Wat Jera doet (`committen main`, `pushen main`) en wat er misging staat in de regel bovenaan het paneel, zoals bij de andere acties.

## Contextmenu

Het menu van een twee-vingerklik op een regel in de bestandsboom, en het veld waarin ik daarna een naam typ.

**Status:** voorstel, 15 november 2026. Gebouwd in de app, nog niet gekozen.

Geef het pad waarop geklikt is en wat er op het klembord van macOS staat.

- Het menu staat op de plek van de klik, op `bg`, met een rand van `lijn-dikte` in `line-strong`. Rechte hoeken, geen schaduw.
- Elke regel is `h-rij` hoog en begint op `pad`, met een icoon van `icoon` groot in `mute`, dan `gap`, dan het woord. Onder de muis krijgt een regel het vlak `sel`.
- De regels, in drie groepen gescheiden door een lijn in `line`: `nieuw` · `kopiëren`, `plakken`, `pad kopiëren` · `naam wijzigen`, `naar prullenmand`.
- Bij een bestand dat Documenten toont maar niet bewerkt (dus niet bij markdown en json), staat daarboven `in app openen`, met het icoon van het bestand uit de bestandsboom, en een lijn. Het opent het bestand in de app die macOS ervoor heeft.
- Achter `nieuw` staat het pijltje van een dichte map. Onder de muis gaat rechts ernaast een tweede vak open met de soorten: `map`, een lijn, dan `bestand` en de soorten van bestanden met hun icoon uit de bestandsboom en rechts de extensie in `mute`. Zolang dat vak open is, heeft `nieuw` het vlak `sel`.
- Achter `pad kopiëren` staat hetzelfde pijltje, met ernaast `vanaf projectmap` en `volledig pad` en rechts het pad zelf in `mute`.
- De iconen van de acties zijn eigen lijntekeningen: plus, twee vellen, klembord, potlood, prullenbak. Dit is een uitzondering op "voeg geen icoon toe als een woord volstaat", op verzoek.
- Zolang het menu open is, is de regel waar het bij hoort gekozen: vlak `sel`, `accent`-streep, vet. Elke regel in de bestandsboom krijgt onder de muis het vlak `sel`.
- `plakken` staat in `mute` en doet niets als er geen bestand op het klembord staat.
- Bij de hoofdmap ontbreken `naam wijzigen` en `naar prullenmand`.
- Nieuw en plakken gaan in de map zelf, of in de map waar het bestand in staat.
- Kopiëren en plakken gaan via het klembord van macOS, dus ook van en naar Finder. Een naam die er al is krijgt `kopie` erachter, zoals in Finder. Plakken loopt op de achtergrond. Zolang het loopt, draait het boogje van bezig (`ok`) rechts in de regel van de map, voor het plusteken; daarna ververst de map.
- Het naamveld staat in de regel zelf, met een rand in `line-strong`. Bij naam wijzigen is de naam zonder extensie gekozen; bij een nieuw bestand staat de extensie er al en staat de cursor ervoor. Enter of ergens anders klikken bevestigt, Escape annuleert. Wat er mis is staat rechts in `mute`: `bestaat al`, `geen naam`, `geen / in een naam`.

**Bij een sessie** (voorstel, 15 november 2026): een twee-vingerklik op een sessieregel.

- Bovenaan wat er over de sessie te weten is, een regel per feit: het woord in `mute` links, de waarde rechts in `ink`. Nu alleen `looptijd` (`40 s`, `12 min`, `1 u 12 min`).
- Een lijn in `line`, dan de vier andere soorten uit `claude code`, `terminal`, `codex`, `antigravity` en `gebo`, elk met het teken van zijn merk in `ink` (een terminal: de prompt). De gekozen soort komt in de plaats van de sessie, op dezelfde plek in de lijst. Deze groep staat er alleen zolang ik niets in de sessie typte (1 december 2026). `codex`, `antigravity` en `gebo` staan er alleen als ze op deze Mac staan (25 december 2026).
- Een lijn in `line`, dan `naam wijzigen` (potlood) en `stoppen` (vierkantje), `stoppen` in `bad`.
- Tussen die twee staat bij een Claude-sessie in een repo `naar remote` (wereldbol). Bij een sessie op de laptop staat daar `haal terug` (laptop), en ontbreken `stoppen` en de andere soorten (7 december 2026).
- Boven `naam wijzigen` staat `open ernaast` als de sessie niet al in beeld is (25 december 2026).
- Bij een idle sessie staat onder `naam wijzigen` ook `ongelezen` (vinkje): de sessie staat weer op net klaar, tot ik haar open (8 december 2026).
- Naam wijzigen opent het naamveld in de sessieregel, met de titel gekozen. Stoppen stopt Claude meteen; de sessie staat daarna bij oud.

**Bij de + van een map** (voorstel, 1 december 2026): een twee-vingerklik op het plusteken in de sessielijst.

- De regels `claude code`, `terminal`, `codex`, `antigravity`, `gebo` (de laatste drie als ze op deze Mac staan), elk met het teken van zijn merk in `ink` (een terminal: de prompt). Een klik start die soort erbij in de map. Een gewone klik op de + start Claude Code.

## Dialoog

Een vraag die om een antwoord vraagt voordat de app verder gaat, zoals afsluiten terwijl een sessie bezig is.

**Status:** gekozen op 14 november 2026.

Geef de vraag, de sessies waar het om gaat en de twee antwoorden.

- De kop is de vraag zelf, in vet op `bar`.
- Daaronder staan de sessies waar het om gaat, als gewone sessieregels met hun icoon.
- Onderaan rechts twee knoppen: eerst de veilige (gewoon), dan de actie (hoofd).
- De knop van de actie zegt wat er gebeurt: "Toch stoppen", niet "OK".
- Rand in `line-strong`, rechte hoeken, geen schaduw.
- Gebruik een dialoog alleen voor de vragen hieronder, bij het stoppen van Jera met een sessie die niet klaar is (`Toch stoppen`), bij Overnemen van een sessie die bezig is (`Toch overnemen`) en bij het herstarten voor een update (`Toch herstarten`).
- Ook bij het sluiten van een tab met een sessie die bezig is of op mij wacht: kop `<naam> sluiten?`, de sessies waar het om gaat, `Annuleren` en `Toch sluiten`. Een klik naast de dialoog annuleert.
- In Documenten, bij het sluiten van een tab, het venster of Jera met wijzigingen die niet bewaard zijn: kop `Wijzigingen in <naam> opslaan?`, `Niet opslaan` en `Opslaan`. Een klik naast de dialoog annuleert.
- In Documenten, bij bewaren terwijl het bestand op schijf veranderde: kop `<naam> is op schijf veranderd. Overschrijven?`, `Wijziging weggooien` en `Overschrijven`. Een klik naast de dialoog annuleert.

## Documenten

Het venster dat markdown, tabellen (csv, xlsx), json, afbeeldingen en pdf toont, met een tab per bestand.

**Status:** voorstel, 15 november 2026. Gebouwd in de app, nog niet gekozen.

Geef het pad van het bestand. Een klik in de bestandsboom en een ⌘-klik op een pad in de terminal openen het hier; wat Documenten niet toont, gaat naar de app die macOS ervoor heeft.

- Een eigen venster, één vlak in `bg`, met de titelbalk van het hoofdvenster: `bar`, `h-titelbalk` hoog, ruimte voor de drie knoppen van macOS.
- Per bestand een Tab: het icoon van het bestand uit de bestandsboom, `gap`, de naam. Onder de muis staat rechts het kruis. Hebben twee tabs dezelfde naam, dan staat de map erachter in `mute`. Te weinig ruimte: de naam wordt afgekapt met …
- Rechts in de titelbalk `in app openen`, in `mute`, onder de muis `ink`. Bij markdown en json staat daar `bewerken`, en tijdens het bewerken `lezen`.
- Heeft de actieve tab wijzigingen die niet bewaard zijn, dan staat links daarvan `opslaan`, vet in `ink`. Bij een .env staat het alleen. Na het bewaren is het weg.
- Heeft een tab wijzigingen die niet bewaard zijn, dan staat na de naam een stip in `mute`; onder de muis wordt die het kruis.
- Verandert het bestand op schijf, dan toont de tab de nieuwe versie; de plek blijft.
- **Markdown**: hoogstens 760 px breed, in het midden. Koppen vet in `tekst`, even groot als de tekst. Links in `ink`, onderstreept. Inline code op `bar`. Een codeblok en een tabel met een rand in `line`, de kop van een tabel op `bar` en vet. De taal van een codeblok rechtsboven in `mute`.
- **Tabel** (csv, tsv, xlsx, xls, ods): rijen van `h-rij` met een lijn in `line` eronder en tussen de kolommen. De kopregel vet, met een lijn in `line-strong`. Links de rijnummers in `mute`. Een kolom is zo breed als zijn langste waarde, hoogstens 40 tekens; wat langer is, krijgt …. De lijn rechts van een kolom in de kopregel versleep ik, met 4 px aan beide kanten en de cursor van kolom verslepen: de kolom wordt smaller of breder, minstens 3 tekens, zolang de tab open is. Een kolom met alleen getallen staat rechts. Een werkboek heeft letters boven de kolommen, zoals in Excel, en onderaan een balk op `bar` met een Tab per blad.
- **Json**: de regels van de Bestandsboom, `h-rij` hoog, `inspring` per niveau, met het pijltje van een map. De sleutel in `ink`, dan `:` in `mute`, dan de waarde zoals in json. Een object of lijst toont alleen zijn telling in `mute`: `{3}`, `[12]`. De plek in een lijst (`0`, `1`) in `mute`. Een object of lijst krijgt onder de muis het vlak `sel`; een klik klapt hem open of dicht, met ⌥ ook alles eronder.
- **Afbeelding**: past in het venster met 24 px eromheen, nooit groter dan hij is.
- **Pdf**: de pagina's onder elkaar op `bg`, hoogstens 900 px breed, 24 px ertussen.
- Een fout is één regel in `mute` in het midden: `Geen geldige json: regel 3, teken 14.`
- **Bewerken** (markdown en json): de platte tekst in JetBrains Mono, in `ink` op `bg`, zonder kleuren. Markdown staat even breed en op dezelfde plek als bij lezen en loopt door op de volgende regel. Json heeft regelnummers in `mute`. Een selectie in `line-strong`.
- Lukt bewaren niet, dan staat de fout als één regel in `mute` in de titelbalk, links van `opslaan`: `Geen geldige json: regel 3, teken 14.` Bij de volgende toets gaat hij weg.

## EerderRegel

Een oude sessie in het blok oud onderaan de kolom Sessies, om opnieuw te starten.

**Status:** gekozen op 14 november 2026.

Het icoon van het programma (Claude, Codex, Antigravity of Gebo), 14 px, en de titel, allebei in `ink`. Een klik op de regel zet de sessie voort; er is geen knop.

- Gegroepeerd per dag van het laatste bericht, de nieuwste eerst. Boven elke dag een klein kopje: de dag (`vandaag`, `gisteren`, `9 nov`), op 11 px in `mute`, met rechts het pijltje van een map, onder de + van de mappen in de sessielijst. Een klik op het kopje klapt de dag dicht of open.
- Het blok staat onderaan de kolom, met een lijn van `line` erboven. Het begint met een kop: het pijltje van een map, `oud` en het aantal, in `mute`. Het blok is standaard dicht.
- Open schuift de kop omhoog. Eronder zijn 8 regels te zien, de dagen meegeteld; de rest scrolt binnen het blok.
- Een oude sessie heeft geen statusicoon.

## GitPaneel

Het overzicht van de branches van de repo, rechts naast de terminal.

Geef de branches met hun commits, de dagen, en het moment waarop voor het laatst is opgehaald.

- De branchnamen staan boven de lijnen, getrapt: elke naam op een eigen regel in `branchnaam`, de hoofdbranch bovenaan, in de kleur van zijn lijn.
- Van elke naam loopt een dunne lijn naar het punt van de branch.
- Er is geen datumkolom. Elke dag begint met een lijn in `line`; de naam van de dag staat rechts eronder in `klein` en `mute`. `opgehaald` met het tijdstip staat rechts op een gestippelde lijn in `line-strong`, in `warn` als het langer dan een dag geleden is.
- Alles is recht, net als de rest van Jera: een commit is een bolletje van 6 px, een groep van drie of meer commits hetzelfde bolletje met het aantal ernaast, het eindpunt van een branch een vierkant van 13 px, gevuld als het de map van de tab is. Een merge is een ruit in de kleur van de branch die binnenkomt: 8 px, op de lijn of in het vierkant als de merge het eindpunt is. Een branch splitst af met een rechte hoek. De lijnen zijn 1.5 px.
- Een lijn is vol als het stuk hier en op GitHub staat, gestreept als het nog niet gepusht is, en vaag gestippeld als het alleen op GitHub staat. Waar de branch op GitHub staat, staat een wolkje.
- De lijnen gebruiken `lane-1` tot `lane-4`, in die volgorde.
- De breedte volgt uit het aantal lijnen en de langste naam.
- De knop `git` in de Render-regel klapt het paneel in. Dan krijgt de terminal de volle breedte.
- De graaf zelf (bolletjes, pijlen, groepen met een getal) ligt vast in `app/src/gitpaneel/` van het project.
- Het paneel haalt zelf op: bij het openen en elke 5 minuten zolang het open is.
- Heeft de repo branches van agents (`worktree-agent-…`), dan staat rechtsboven in de kop een knop met hun aantal; die klapt ze in en uit.
- Is er een branch die op GitHub verder is en die `update` kan bijwerken, dan staat links daarvan (of op diens plek) de knop `update alles`, 8 px ertussen: die haalt op en werkt elke branch bij die dat kan. De breedte houdt rekening met de knoppen, zodat ze nooit over de naam van de hoofdbranch vallen.

Voorstel, 25 december 2026, al gebouwd in de app:

- Zijn er meer dan veertien branches, dan staan de laatste er en komt de rest met de knop `47 meer ▸` in de kop. Vanzelf wordt het paneel hoogstens 560 px breed. Is de kop hoger dan 60% van het paneel, dan scrollt hij mee.
- Een staat van de hele repo is een rij bovenaan van `h-rij` plus 8 px, met links wat er is en rechts de knop voor de volgende stap: `los 2be8813` met `Maak branch`, `merge bezig` met `commit`, `geparkeerd 2 · naam` met `Zet terug`.
- Een fout is dezelfde rij met de knoppen eronder: `Opnieuw`, `Melding` (klapt de tekst van git open, in `klein` en `mute`) en `Kopieer`. Is er een commando dat helpt, dan staat dat er in `mute`, en kopieert de knop dat.
- Is er nog geen graaf, dan staat er een LegeStaat: `Git ontbreekt`, `Geen git in deze map` of `Nog geen commits`.
- Past een branchnaam niet in de graaf, dan staat hij voluit bovenaan zijn menu, in `mute`.

## Knop

Een knop met een woord, voor een actie in een rij of in een dialoog.

**Status:** gekozen op 14 november 2026.

Geef het woord en de soort: gewoon, gevaar of hoofd.

- Gewoon: tekst in `ink`, rand in `line-strong`, hoogte `h-knop`.
- Gevaar: tekst in `bad`, voor wat iets stopt of sluit.
- Hoofd: vlak in `ink` met tekst in `bg`. Hoogstens één per dialoog.
- Het woord is een werkwoord: Hervat, Openen, Stoppen, Overnemen.
- Gebruik geen `accent` als vlak van een knop.

## LegeStaat

Wat er staat als een lijst leeg is: één regel en de knop die de lijst vult.

**Status:** gekozen op 14 november 2026.

Geef wat er ontbreekt en de actie die het laat verschijnen.

- Eén korte regel in `mute`, daaronder één gewone knop.
- De regel zegt wat er niet is. De knop zegt wat je doet.
- Geen icoon, geen tekening, geen uitleg over het scherm.
- Een fout gebruikt dezelfde vorm, met in de regel wat er misging en in de knop wat je kunt doen: "Render is niet bereikbaar." met de knop Opnieuw.

## Openen

Het scherm waarin ik een map open, een repo van GitHub kloon of een recente map kies.

**Status:** voorstel, 15 november 2026. Gebouwd in de app, nog niet gekozen.

Geef de mappen die ik het laatst in Jera opende, en de repo's op GitHub.

- Een vak op `bg`, met een rand van `lijn-dikte` in `line-strong`. Rechte hoeken, geen schaduw. Het hangt direct onder de tab `+ map`: de bovenrand valt samen met de lijn onder de titelbalk, de linkerrand met de lijn links van de tab. Het ligt boven de rest; klikken ernaast of Escape sluit het.
- Bovenaan twee regels van `h-rij` hoog, met een icoon van `icoon` groot: `open` met het icoon van een map, `clone repository` met het icoon van git, beide uit de set van de bestandsboom. Daarna een lijn in `line`.
- Daaronder het zoekveld, met een lijn in `line` eronder als er een lijst volgt. Typen filtert de lijst: elk woord moet in de naam staan. De eerste regel die past is gekozen. Past er niets, dan staat er één regel in `mute`: `Geen map met deze naam.`
- Daaronder de recente mappen, de laatste eerst. Eén kolom: de naam, en klein eronder (11 px, `mute`) het pad met ~ voor de thuismap. Zo'n regel is hoger dan `h-rij`, omdat er twee regels tekst in staan.
- `clone repository` toont onder het zoekveld mijn repo's op GitHub in plaats van de recente mappen, op dezelfde manier: de naam, en klein eronder eigenaar/naam. De regel `clone repository` is dan vet. Tijdens het klonen staat onder de naam `klonen`, bij een fout `bestaat al` of `mislukt`. Escape of nog een klik op `clone repository` gaat terug.
- De gekozen regel heeft het vlak `sel` met de streep in `accent` links, zoals een sessieregel. Bij het openen is dat de eerste van de lijst. Pijltjes verplaatsen hem, ook naar de twee regels bovenaan. Enter of een klik kiest.
- Nieuw project (⌘N) toont alleen het veld, voor de naam, met rechts wat er mis is: `geen naam`, `geen / in een naam`, `bestaat al`.
- Een adres met https of ssh in het zoekveld geeft één regel om dat te klonen.
- Kan Jera GitHub niet lezen, dan staat er één regel in `mute` met de knop die het oplost: `gh ontbreekt` met `Installeren`, `gh is niet ingelogd` met `Inloggen`, `geen internet` met `Opnieuw`.

## Poortenpaneel

De lade boven de teller: de poorten waarop iets luistert, de agent-browsers en de artifacts van het project in de actieve tab.

**Status:** gekozen op 14 november 2026.

Geef per poort het nummer, het commando en de sessie die haar startte; per agent-browser de sessie en een plaatje; per artifact de titel en de sessie.

- Drie kopjes: `Poorten`, `Browsers` en `Artifacts`. Een kopje zonder regels staat er niet.
- Het poortnummer staat vooraan in vet, met cijfers van gelijke breedte.
- Het commando in `ink`, de sessie erachter in `mute`. Een poort zonder sessie noemt haar map.
- Openen is een gewone knop, Stoppen en Sluiten zijn een knop van de soort gevaar.
- Is de sessie er niet meer, dan staat er `sessie gestopt`, en in het kopje `Stop gestopte` of `Sluit gestopte`.

## RenderRegel

Een smalle regel boven de terminal met de services van het project bij Render.

Geef per service de naam, of de laatste deploy gelukt is, en het adres van de live app.

- Per service een icoon en de naam in vet: vinkje in `ok` voor live, kruis in `bad` voor een mislukte deploy.
- Een klik op de naam opent de live app in Safari. Bij een mislukte deploy opent de klik de logs bij Render.
- Het adres staat niet in beeld.
- Helemaal rechts staat de knop `git`, die het git-paneel in- en uitklapt. Open heeft hij een streep in `accent` eronder.
- Heeft het project geen services bij Render, dan staat alleen de knop `git` in de regel.

## Schakelaar

Wisselt de linkerkolom tussen Sessies en Bestanden.

Geef de twee standen en welke actief is.

- Kleine letters in `tekst`, de actieve stand vet met een streep van `streep` in `accent` eronder.
- De andere standen zijn `mute`.
- Hoogte `h-schakelaar`, met een lijn van `line` eronder.
- Gebruik dit alleen voor deze twee standen. Voor andere keuzes binnen een scherm is het te zwaar.

## Sessieregel

Eén regel per sessie: het statusicoon en de titel die Claude Code aan de sessie geeft.

Geef per sessie de status en de titel, en per groep de naam van de map.

- Het icoon staat voor de titel, met `gap` ertussen. Er staat geen statuswoord in de regel.
- De gekozen sessie heeft het vlak `sel`, vette tekst en een streep van `streep` in `accent` links.
- Een idle sessie heeft een titel in `mute`.
- Een te lange titel wordt afgekapt met een beletselteken.
- Boven elke groep staat de map in `mute`, met rechts een plusteken om daar een sessie te starten.
- Elke regel is `h-rij` hoog. Maak geen regel van twee regels tekst.
- Een sessie met agents heeft rechts het pijltje van een map in `mute`; het klapt Agents onder de regel open en dicht. Dicht staat helemaal rechts, na het pijltje, in `mute` hoeveel agents bezig zijn: `2`. Is er geen bezig, dan staat er geen getal. Zie Agents.
- Een sessie op de laptop heeft rechts een wereldbol van `icoon` groot: `ok` met verbinding, `bad` zonder, `mute` zolang ze onderweg is. Onder de muis staat het woord.
- Slepen verplaatst een sessie binnen haar map. Onder de muis hangt de titel; een lijn van `streep` in `accent` toont waar de sessie komt.
- Een twee-vingerklik opent het menu van de sessie, zie Contextmenu. Zolang het open is, heeft de regel het vlak `sel`.
- Een naam die ik de sessie gaf, staat in plaats van de titel van Claude. Leeg maken zet de titel terug.

## Statusicoon

De vijf statussen van een sessie en de twee van een service, elk met een eigen vorm en kleur.

Geef de status. Het icoon levert zelf zijn woord als tooltip en als label voor schermlezers.

- bezig: draaiend boogje in `ok`.
- wacht op antwoord: rondje met vraagteken in `warn`.
- wacht op toestemming: slot in `bad`.
- net klaar: vinkje in `ok`.
- idle: streepje in `mute`.
- live: vinkje in `ok`. deploy mislukt: kruis in `bad`.
- Een agent: bezig is het boogje, klaar het vinkje in `ok`, gestopt het streepje in `mute`.
- Maat `icoon`. Zet het woord er in de app niet naast; in dit voorbeeld staat het erbij om de iconen te benoemen.
- Gebruik deze kleuren en vormen nergens voor iets anders dan status.

## Tab

Een tab per git-repo, in de titelbalk naast de vensterknoppen.

Geef per tab de naam van de repo en het aantal sessies. Eén tab is actief.

- De actieve tab heeft de grond `bg`, vette tekst en een streep van `streep` in `accent` erboven.
- Een niet-actieve tab is `mute` op `bar`, met een lijn van `line` links.
- Na de laatste tab staat `+ map`, om een map toe te voegen.
- Voor de naam staat het statusicoon van de slechtste sessie in de tab: toestemming boven antwoord boven net klaar boven bezig boven idle. Zonder sessies geen icoon.
- Onder de muis staat op de plek van het aantal een kruisje in `mute`, onder de muis `ink`. Het sluit de tab en stopt de sessies erin; werkt er een sessie of wacht die op mij, dan vraagt een Dialoog het eerst.

## Terminal

Het vlak waarin Claude Code draait, met dezelfde grond als de rest van het venster.

De inhoud komt van Claude Code zelf. De app bepaalt alleen de letter, de grond en de kleuren.

- Letter `terminal`, op `bg`, met `tab-pad` marge links en rechts.
- Gedempte regels in `mute`, een geslaagde stap met een bolletje in `term-green`, de bezig-regel in `term-accent`.
- Een diff kleurt de hele regel: `term-del` voor weg, `term-add` voor erbij, met tekst in `ink`.
- Het invoerveld heeft een rand in `line-strong`, hoogte `h-invoer` en rechte hoeken.
- Een pad in de terminal is aan te klikken en opent het bestand.
