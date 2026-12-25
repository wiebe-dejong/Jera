Jera is een Mac-app waarin één persoon zijn Claude Code-sessies draait en overziet. Het venster moet in één blik zeggen welke sessie op hem wacht. Alles hieronder dient dat.

## Taal

- Schrijf Nederlands, in kleine letters waar het een label is: `poorten`, `git`, `agent-browser`.
- Gebruik voor de status altijd deze vijf woorden: bezig, wacht op antwoord, wacht op toestemming, net klaar, idle. Een agent heeft er drie: bezig, klaar, gestopt.
- Zet geen zin in het scherm die het scherm uitlegt. Wat ertoe doet is een label, een kolom of een icoon.
- Toegestaan als één korte regel: een leeg scherm ("Nog geen sessie in deze map."), een fout met wat te doen, en de vraag in een dialoog.

## Kleur

- Het venster is één vlak in `bg`, op de linkerkolom na: die heeft het vlak `bar`, zoals de titelbalk. Scheid de andere panelen met een lijn van `lijn-dikte` in `line`, nooit met een ander vlak of een schaduw.
- Alleen de titelbalk en de linkerkolom (`bar`), de gekozen rij en wat onder de muis staat (`sel`) hebben een eigen vlak.
- Tekst is `ink`. Wat minder telt is `mute`: mapnamen, tellers, niet-actieve tabs, idle sessies.
- `accent` is alleen een streep van `streep` dik. Die zegt wat actief of gekozen is. Maak er nooit een vlak of tekst van.
- `ok`, `warn` en `bad` zijn alleen status. Gebruik ze nergens als versiering.
- `warn` is alleen voor iconen. Zet er geen tekst in.
- De kleuren `lane-1` tot `lane-4` horen bij de lijnen van het git-paneel en komen nergens anders voor.
- De kleuren `team-blue` tot `team-red` zijn alleen voor de naam van een teamlid in Agents, op `bg`. Claude Code geeft elk teamlid een van deze acht kleuren. Groen, geel en rood lijken op de status; het icoon ervoor zegt de stand, de naam niet.
- Elk onderdeel werkt in donker en licht met dezelfde namen. Gebruik nooit een losse kleurwaarde.

## Letter

- Eén letter voor alles: JetBrains Mono, via `mono`.
- Zet tekst in `tekst`. Maak vet (`tekst-vet`) wat actief of gekozen is, en de naam van een service.
- De terminal gebruikt `terminal`, met meer regelhoogte.
- Geen hoofdletters als stijl, geen cursief, geen andere maten dan in de tokens.

## Maat en vorm

- Elke rij in een lijst is `h-rij` hoog en begint op `pad` van de rand.
- Tussen een icoon en zijn tekst zit `gap`.
- Alles is recht (`hoek`). Geen ronde hoeken, geen schaduw.
- Een gekozen rij loopt van rand tot rand van zijn kolom.

## Status

Elke sessie toont één icoon van `icoon` groot, voor de titel, zonder woord. Het woord is de tooltip en het label voor schermlezers.

| Status | Icoon | Kleur |
|---|---|---|
| bezig | draaiend boogje | `ok` |
| wacht op antwoord | rondje met vraagteken | `warn` |
| wacht op toestemming | slot | `bad` |
| net klaar | vinkje | `ok` |
| idle | streepje | `mute` |

- Elke status heeft een eigen vorm. Vertrouw nooit op kleur alleen.
- Een idle sessie heeft ook een gedempte titel.
- Een service bij Render gebruikt dezelfde taal: een vinkje in `ok` voor live, een kruis in `bad` voor een mislukte deploy.
- Een agent ook: het boogje in `ok` voor bezig, een vinkje in `ok` voor klaar, een streepje in `mute` voor gestopt. Een teamlid houdt zijn kleur, ook als hij klaar of gestopt is.

## Iconen

- Iconen zijn lijntekeningen van 14 px op een raster van 16, lijn 1.8 tot 2.2 dik, ronde uiteinden.
- Uitzondering: de iconen van bestanden en mappen in de bestandsboom komen uit Lucide en Catppuccin of zijn eigen tekeningen, in `mute`, of in kleur uit GitLab en Catppuccin.
- Er zijn alleen statusiconen, het kruis, het pijltje van een map, het plusteken en de iconen van bestanden en mappen in de bestandsboom. Voeg geen icoon toe als een woord volstaat.
- Uitzondering: in het Contextmenu staat voor een soort sessie het teken van zijn merk (Claude, Codex, Antigravity, en de X van Gebo), gevuld, `icoon` groot, in `ink`. Een terminal heeft de prompt als lijntekening.
- Geen emoji.

## App-iconen

Maten van het teken in een vlak van 1024: dikte 62, hoogte 634, en 36 tussen < en >.

- Het teken staat in het midden: boven en onder evenveel ruimte, links en rechts ook.
- Donker is `#F4F5F0` op `#1D3A2A`, licht is omgekeerd.
- Lever een app-icoon aan als vol vierkant, zonder eigen hoeken, rand of schaduw. Die geeft macOS.

## Beweging

- Alleen het boogje van bezig draait, 1,1 s per rondje.
- Bij "verminder beweging" in macOS staat het stil.
- De cursor knippert waar ik typ, in de terminal en in een invoerveld: een halve seconde aan, een halve seconde uit. Tijdens het typen en zonder focus knippert hij niet.

## Onder de muis

- Een rij die aan te klikken is krijgt het vlak `sel`, zonder streep en zonder vet: een sessieregel, een agent, de kop `oud`, een dag en een sessie in het blok oud, een regel in de bestandsboom, in Openen en in het Contextmenu.
- Een woord of teken in `mute` dat aan te klikken is wordt `ink`: een niet-actieve tab, `+ map`, `sessies` en `bestanden`, `git`, het plusteken bij een map, het pijltje van agents.
- Een knop met een rand krijgt het vlak `sel`. De eigenaar in het git-paneel ook, zo hoog als de knop ernaast.
- Het statusicoon van een sessie toont na een halve seconde zijn woord in een kaartje: `bg` met een rand in `line-strong`. Een agent toont zo zijn opdracht en wat hij doet, zie Agents.
- De gekozen rij en het actieve woord veranderen niet. Wat niet aan te klikken is ook niet.
- De muisaanwijzer blijft een pijl.

## Onderdelen

Alle onderdelen zijn gekozen: Tab, Schakelaar, Sessieregel, Agents (de agents onder een sessie: de subagents die bezig zijn en de teamleden), Statusicoon, RenderRegel, Terminal, GitPaneel, Knop, Bestandsboom, EerderRegel (de regel in het blok oud), Poortenpaneel, Dialoog en LegeStaat.

- Voorstel: de vaste tab van de Jera-sessie, de eerste in de rij met projecttabs: het teken ᛃ in `ink` en het statusicoon van de sessie erachter. De rij begint op de lijn van de linkerkolom; boven de kolom staat geen tab. Geen aantal en geen kruisje. Al gebouwd in de app.
- Voorstel: Contextmenu, het menu van een twee-vingerklik in de bestandsboom. Al gebouwd in de app.
- Voorstel: Openen, het scherm waarin ik een project kies of een nieuw maak. Al gebouwd in de app.
- Voorstel: Statusbalk, de rij onderaan rechts van de linkerkolom: `h-rij` hoog, op `bg`, met een lijn erboven, op één lijn met de kop `oud`. Rechts de teller: `poorten`, `browsers` en `artifacts` met hun aantal; een soort met 0 staat er niet. Een klik opent het Poortenpaneel als lade boven de teller, over de terminal, rechts tegen de rand. Gekozen op het bord in `stijl/server/`. Al gebouwd in de app.
- Kaartje in de kolom (gekozen op 8 december 2026, `stijl/slepen/`): na het loslaten van een bestand uit Finder, onder in de linkerkolom boven `oud`, met een lijn in `line-strong` erboven. Een kop van `h-rij` op `bar` met een vinkje in `ok`, `pad gekopieerd` en het kruis; daaronder op `bg` het pad, de map in `mute` en de naam vet. Na vijf seconden weg, niet zolang de muis erop staat.
- Voorstel: Poortenpaneel, de lade is 460 breed, zodat er van een commando iets te lezen blijft. De knop Stoppen wordt `Stopt…` in `mute`, en na vijf seconden Forceren als het proces niet wil stoppen; lukt het niet, dan staat er even `Mislukt`. Al gebouwd in de app.
- Voorstel: UpdateRegel, links in de Statusbalk, alleen als er iets te melden is. Een tekst in `mute` (`Jera 0.6.0 staat klaar`, `Jera 0.6.0 ophalen 43%`, of wat er misging), een Knop die erbij hoort (`herstarten`, `opnieuw`, `kopieer commando`, `wat is er nieuw`) en een kruis bij wat weg mag. De vraag bij het herstarten en de notities van een versie staan in een Dialoog. Gebouwd in `app/src/venster/update_regel.rs`.
- Voorstel: Documenten, het venster dat markdown, tabellen, json, afbeeldingen en pdf toont. Al gebouwd in de app.
- Voorstel: de rijen met een staat of een fout bovenaan het GitPaneel, zie daar. Al gebouwd in de app.
- Voorstel: CommitView, wat er in het git-paneel staat zolang ik commit: de bestanden met een vinkje, het bericht en `commit` en `commit en push`. Al gebouwd in de app.
- Voorstel: Eindregel, de rij onder een terminal waarvan het programma met een fout stopte of niet startte: `h-rij` hoog, met een lijn erboven. Links in `mute` `gestopt met code 1` of `niet gestart`, rechts de knoppen `opnieuw` en `sluiten`. Enter is `opnieuw`. De uitvoer blijft erboven staan. Al gebouwd in de app.
- Voorstel: Zoekveld in de terminal (⌘F), rechtsboven over de terminal, in het vak van het Contextmenu: `zoek` in `mute`, het invoerveld, en `niets` in `mute` als er niets gevonden is. De vondst staat in de kleur van een selectie. Al gebouwd in de app.
- Voorstel: Meldingregel, wat er misging en geen eigen plek in beeld heeft: onderaan over de hele breedte, `h-rij` hoog op `bar`, met een lijn erboven. Een punt in `bad` of `warn`, de tekst, rechts de Knoppen (`Toon in Finder`, `Melden`) en het kruis. Hooguit drie onder elkaar; hij blijft staan tot het kruis. Al gebouwd in de app.
- Voorstel: Probleem melden, een eigen venster met de tekst die iemand kan delen, om te bewerken, en onderaan `Logboek openen`, `Logboek wissen`, `Kopiëren` en `Open GitHub`. Al gebouwd in de app.
- Voorstel: Sneltoetsen, een eigen venster met per groep de actie links en de toetsen rechts in `mute`, in rijen van `h-rij`. Al gebouwd in de app.
- Voorstel: alleen lezen in Documenten: regels zonder opmaak, met de reden in `mute` in de titelbalk (`alleen lezen, geen UTF-8`). Al gebouwd in de app.
- Voorstel: RenderRegel, aanvulling: het boogje in `ok` zolang een deploy bezig is, en een streepje in `mute` voor een gepauzeerde service of een status die niet zeker is. Onder de muis de status, met in `mute` de commit die live staat. Al gebouwd in de app.
- Voorstel: Dialoog met een veld, voor de API-sleutel van Render: de kop `Render`, het label `API-sleutel` boven een veld met bolletjes, een fout in `bad` eronder. Links `Sleutel maken bij Render`, of `Verwijderen` in `bad` als er een sleutel is; rechts `Annuleren` en `Opslaan`. Al gebouwd in de app.
- Voorstel: Sessieregel van buiten Jera: het statusicoon, de titel en rechts de knop `Overnemen`; geen vlak onder de muis, want er is geen terminal te kiezen. Zonder knop als de sessie in een andere Jera of zonder terminal draait. Al gebouwd in de app.
- Voorstel: EersteStart, een lijst op de plek van de terminal zolang er iets ontbreekt. Per regel van `h-rij` een icoon, de naam in `ink`, de staat in `mute` en de Knop die het oplost: `Claude Code`, `login`, `git` en `project`. Het icoon is het boogje voor bezig, het vinkje voor in orde en het streepje voor de rest. Onder de lijst staat de terminal waarin een knop zijn commando draait, met het commando en een kruis erboven. Al gebouwd in de app.
- Voorstel: Tweede terminal. Twee terminals naast elkaar met een lijn in `line` ertussen, die te verslepen is. Boven elk een kop van `h-rij`: het statusicoon, de titel en een kruis; de titel van de gekozen sessie is vet in `ink`, de andere is `mute`. In de sessielijst heeft de sessie ernaast het vlak `sel`, zonder streep. Zolang ik een sessie sleep, staat er waar ze komt een vlak in `bar` met een gestreepte rand in `accent`. Al gebouwd in de app.
- Voorstel: de Dialoog bij het stoppen van Jera noemt het aantal sessies dat niet klaar is, en per sessie het project in `mute`. Er zijn hoogstens acht regels te zien, de rest scrolt. Al gebouwd in de app.
- Voorstel: Focus, waar het toetsenbord is. Een rand van 2 px in `ink` binnen het vlak, alleen na een toets en nooit na een klik. Een gevulde Knop krijgt hem buitenom, met 2 px `bg` ertussen. Een veld toont de cursor. Gebouwd in `app/src/toegankelijk.rs`.
- Voorstel: toetsen. Tab en Shift-Tab gaan langs wat aan te klikken is, Enter en spatie klikken. Een rij tabs is één stop, met pijlen, Home en End erbinnen. Een lijst kiest met de pijlen. In de terminal en in een editor zijn Tab en de pijlen van het programma of de tekst: uit de terminal met ⌘J en ermee terug, uit een editor met Escape.
- Voorstel: Dialoog, het gedrag: de focus begint in het veld of op de hoofdknop, en op geen knop als die iets weggooit; Tab blijft erin, Escape sluit, en de focus gaat terug naar waar hij was. Gebouwd in `app/src/dialoog.rs`.
- Voorstel: schermlezer. Elke knop, tab, rij, lijst, melding en elk veld heeft een rol en een naam in de gekozen taal; wat een icoon toont staat er in woorden bij (`orbit-web, live`).
- Voorstel: Tab, bij veel tabs: ze schuiven, de gekozen tab blijft in beeld en `+ map` blijft staan. Een naam wordt hoogstens 180 px breed. Al gebouwd in de app.
- Voorstel: Focus. Wat de focus van het toetsenbord heeft, krijgt een ring van `streep` dik in `ink`, binnen zijn randen, zodat er niets verschuift; op de hoofdknop is de ring `bg`. Alleen na een toets, niet na een klik: een klik laat de focus in de terminal. Een lijst is voor Tab één halte. Al gebouwd in de app.
- Voorstel: Toetsen. ⌘J gaat uit de terminal naar de linkerkolom en terug, Escape sluit wat erover ligt en gaat anders terug naar de terminal. Pijlen, Home en End gaan door tabs, sessies, bestanden, `oud` en een menu; links en rechts klappen dicht en open; Enter of spatie kiest; ⌃Enter of ⇧F10 opent het menu van een rij. In de tabs sluit wissen een tab, in de sessies verschuift ⌥ met een pijl omhoog of omlaag de sessie, en op de lijn naast een paneel verschuiven links en rechts die lijn. Al gebouwd in de app.
- Voorstel: Schermlezer. Elke knop, rij, tab en vraag heeft een rol en een naam in de taal van Jera; een sessie noemt haar status in woorden. Al gebouwd in de app.
- Voorstel: EersteStart, aanvulling: passen de knoppen van een regel niet naast elkaar, dan staan ze onder elkaar. Al gebouwd in de app.
- Verander niets aan een onderdeel zonder nieuwe keuze.
- Bouw een nieuw scherm uit bestaande onderdelen. Is er een nieuw onderdeel nodig, voeg het dan eerst hier toe als voorstel.
