# Jera: spec

Besloten is alleen wat onder "Besloten" staat; wat daar onder "Keuzes van 2026-12-25" staat, heb ik nog niet nagekeken. "Ik" is hier de maker van Jera.

## Doel

Eén Mac-app waarin ik mijn Claude Code-sessies draai en overzie. Die vervangt PyCharm als host voor Claude-terminals.

Erin:
- de sessies per project, met hun status;
- de bestanden van het project;
- de poorten waarop iets luistert, en de agent-browser;
- een git-overzicht;
- de services van het project bij Render, met hun deploystatus.

Niet erin:
- een browser: openen gaat in Safari;
- viewers voor andere documenten dan die in Documenten: die openen in een externe app;
- een IDE: voor de debugger blijft PyCharm.

## Gemeten werkwijze

Gemeten op 2026-11-04:
- Claude doet het werk: start zelf de dev-servers, maakt ~77% van de commits, pusht, en regelt deploys en database via MCP.
- Ik draai vaak 7 sessies tegelijk.
- Ik controleer in Safari.
- Servers en poorten raken een rommel: ~25 poorten, honderden keren `kill` en `lsof`.

## Besloten

| Onderwerp | Keuze | Datum |
|---|---|---|
| Stack | GPUI met GPUI Kit (Rust) | 2026-11-14 |
| Terminal, kern | `alacritty_terminal` | 2026-11-14 |
| Terminal, tekenen in GPUI | Zelf bouwen | 2026-11-14 |
| Sessie starten | Ik kies een map en start daar een Claude-sessie | 2026-11-14 |
| Tab | Eén tab per git-repo. Een map zonder git is zijn eigen tab. Een worktree valt onder zijn repo | 2026-11-14 |
| Groep | Binnen een tab staan de sessies gegroepeerd per map: de hoofdmap of een submap | 2026-11-14 |
| Sessie | Eén regel per sessie, met de titel die Claude Code eraan geeft en de status. Zolang er nog geen titel is, staat er de naam die Claude Code van de map afleidt | 2026-11-14 |
| Volgorde van sessies | Ik versleep een sessie omhoog of omlaag binnen haar map; een lijn toont waar ze komt. Een nieuwe sessie komt onderaan | 2026-12-08 |
| Linkerkolom | Eén kolom met een schakelaar: Sessies of Bestanden | 2026-11-14 |
| Sessies | De lijst toont alle sessies van de tab, ook als hun terminal niet open staat | 2026-11-14 |
| Bestanden | De mappen en bestanden van het project. Een klik op een bestand opent het in Documenten, of in een externe app als Documenten het niet toont. Bij elke map kan ik er een sessie starten | 2026-11-15 |
| Bestand uit Finder | Ik laat het overal in het venster los. Het wordt gekopieerd naar de hoofdmap, of naar de map onder de muis in Sessies of Bestanden; tijdens het slepen staat die map in beeld. Ik blijf waar ik ben. Het pad vanaf de hoofdmap staat op het klembord, en vijf seconden in een kaartje onder in de linkerkolom, zonder knoppen op het kruisje na. Gekozen uit vijf, `stijl/slepen/` | 2026-12-08 |
| Terminals in beeld | Standaard één. Een tweede ernaast door een sessie te slepen of met "open ernaast" | 2026-11-14 |
| Sessiestatus | Per sessie is te zien: bezig, wacht op antwoord op een vraag, wacht op toestemming, net klaar, of idle (klaar en doet niets) | 2026-11-14 |
| Schermen bij de start | Vraagt Claude Code bij de start of ik de map vertrouw of een MCP-server wil gebruiken, dan toont de sessie "wacht op toestemming" | 2026-11-14 |
| Net klaar en idle | "Net klaar" wordt "idle" zodra ik de sessie open. Met `ongelezen` in het menu van een idle sessie zet ik haar terug op "net klaar", tot ik haar weer open. Een Claude-sessie is ook klaar als er nog een shell op de achtergrond draait | 2026-12-08 |
| Status tijdens Bestanden | De knop Sessies krijgt een stip als een sessie op mij wacht | 2026-11-14 |
| Herstart | Na een herstart van Jera komen mijn tabs en sessies terug, in dezelfde volgorde, met dezelfde tab en sessie gekozen. Claude, Codex, Antigravity en Gebo gaan verder in hun eigen gesprek, een terminal is een nieuwe shell in dezelfde map. Een sessie zonder gesprek start opnieuw. Wat bezig was, gaat niet vanzelf verder. Een sessie die ik zelf sloot komt niet terug, een map die er niet meer is ook niet | 2026-12-24 |
| Dock-icoon | Het getal is het aantal sessies, in alle tabs, dat wacht op antwoord of op toestemming. Bij nul staat er niets | 2026-12-24 |
| Sessies van buiten Jera | Een sessie die buiten Jera draait, bijvoorbeeld in PyCharm, staat in de lijst met haar status en een knop Overnemen. Haar terminal is niet te zien | 2026-11-14 |
| Overnemen | Jera stopt de sessie op de oude plek en zet hetzelfde gesprek voort in een eigen terminal. Is de sessie bezig, dan vraagt Jera eerst om bevestiging | 2026-11-14 |
| Afsluiten | Sluit ik Jera terwijl een sessie bezig is, dan waarschuwt Jera eerst | 2026-11-14 |
| Oude sessies | Onderaan de kolom Sessies staat het blok oud, standaard dicht. Open schuift de kop omhoog en zijn er eronder 8 regels te zien; de rest scrolt binnen het blok. Het toont de oude sessies van de tab, van Claude Code, Codex, Antigravity en Gebo door elkaar, met het icoon van het programma en hun titel, gegroepeerd per dag van het laatste bericht onder een klein kopje dat dichtklapt, met het pijltje rechts. Een klik op een oude sessie zet die voort in haar programma, in een nieuwe terminal. Gesprekken zonder titel, zoals die van `codex exec` en `agy -p`, en gearchiveerde gesprekken staan er niet in. Dit verving de stand Eerder in de schakelaar | 2026-11-14 |
| Browser | Geen browser in de app. Openen gaat in Safari | 2026-11-14 |
| agent-browser | Ik zie wanneer er een agent-browser draait, en ik kan die sluiten | 2026-11-14 |
| Bestand openen | Markdown, csv, tsv, xlsx (en xls, ods), json, png, jpg, gif, webp, svg en pdf in Documenten, en een `.env` (ook `.env.local` enzovoort) direct in de editor daar; al het andere, ook html, in de standaard-app die macOS voor dat bestandstype heeft | 2026-11-15 |
| Documenten | Eén apart venster met een tab per bestand. Een bestand dat al open is, krijgt geen tweede tab. Verandert het bestand op schijf, dan toont de tab de nieuwe versie en blijft de plek. Rechts in de titelbalk `in app openen`, ook in het menu van een twee-vingerklik in Bestanden; bij markdown en json staat het op geen van beide plekken. ⌘W sluit een tab, de laatste sluit het venster | 2026-11-15 |
| Documenten, per soort | Markdown opgemaakt, koppen vet en even groot als de tekst. Tabellen met rijnummers en alleen de rijen in beeld getekend; een werkboek met letters boven de kolommen en een tab per blad onderaan, kommagetallen met hoogstens vier decimalen. De lijn rechts van een kolom in de kopregel versleep ik om hem smaller of breder te maken, minstens 3 tekens; die breedte geldt per blad zolang de tab open is en blijft als het bestand verandert. Json als boom, ⌥-klik klapt alles eronder. Pdf als pagina's op `bg`, getekend door CoreGraphics. Een afbeelding past in het venster, nooit groter dan hij is | 2026-12-21 |
| Documenten, bewerken | Alleen markdown, json en `.env`-bestanden, als platte tekst, zonder kleuren. Rechts in de titelbalk wisselt `bewerken` en `lezen`; lezen toont ook wat nog niet bewaard is. `opslaan`, links daarvan zodra ik iets wijzigde, en ⌘S bewaren, json alleen als het geldig is. Een tab met wijzigingen die niet bewaard zijn heeft een stip. Schrijft een sessie in het bestand en heb ik niets gewijzigd, dan neemt de editor dat over; heb ik wel iets gewijzigd, dan vraagt bewaren of ik wil overschrijven. Sluiten (tab, venster of Jera) met wijzigingen vraagt of ik wil bewaren. Andere soorten bewerk ik niet in Jera | 2026-11-15 |
| Paden in de terminal | Een pad in de terminal is aan te klikken en opent het bestand, in Documenten als het dat toont | 2026-11-15 |
| Scrollen in de terminal | Vraagt het programma zelf om de muis (Codex), dan gaat het wieltje als muisknop naar het programma. In een volledig scherm zonder muis (less, Antigravity) wordt het wieltje pijltjes. Anders (Claude Code, een shell) scrolt de geschiedenis van de terminal. Gemeten met Codex 0.179.0; Antigravity alleen tot het inlogscherm | 2026-12-21 |
| Selecteren in de terminal | Slepen selecteert per teken, na twee klikken per woord, na drie per regel. De selectie volgt de muis ook buiten de terminal en buiten het venster. Staat de muis boven de eerste of onder de laatste regel, dan scrolt de terminal vanzelf mee, sneller naarmate de muis verder weg staat. Vraagt het programma zelf om het slepen (Codex, Gebo, OpenCode), dan gaat de linkerknop naar het programma: het selecteert, scrolt mee aan de rand en kopieert bij het loslaten zelf. Met ⇧ selecteert Jera daar, zonder meescrollen. Antigravity en Claude Code gebruiken de geschiedenis van de terminal. Gemeten met Codex 0.179.0, Gebo 2.6.6-fork.3, OpenCode 2.6.6 en Antigravity 1.6.1 | 2026-12-25 |
| Poorten | Een lijst van de poorten waarop iets luistert, van het project in de actieve tab. Per poort: stoppen en openen | 2026-11-15 |
| Poorten, welke | Alleen wat bij het project in de actieve tab hoort: een poort, browser of artifact van een sessie die in die map liep (ook als ze niet meer draait: dan heet het wees), of een poort van een proces dat in die map is gestart. Een poort van Docker hoort bij de map waaruit docker compose de container startte. Een server hoort bij de sessie waarin ze startte, welke soort dat ook is: Claude Code, Codex, Antigravity, Gebo of een terminal. De eigen poorten van die programma's, macOS en apps uit Applications staan er niet bij. Luisteren een server en zijn werkers op dezelfde poort, dan is dat één regel. Er is geen knop Alles. De getallen in de teller tellen hetzelfde | 2026-11-15 |
| Poorten, indeling | Het paneel heeft drie kopjes: Poorten, Browsers, Artifacts. Een kopje zonder regels staat er niet. Elke regel noemt de sessie die het startte; een poort zonder sessie noemt zijn map. Een agent-browser heet naar zijn sessie, niet naar de naam die agent-browser hem geeft (zoals `default`). Vervangt de groepen per sessie | 2026-11-15 |
| Poorten, commando | Per poort staat het commando dat luistert, zoals `next dev` of `uvicorn app:main`, niet alleen de procesnaam | 2026-11-15 |
| Sessie met server of browser | Vervallen: het icoon achter de titel in de sessieregel is weg sinds de teller rechtsonder staat (`stijl/server/`) | 2026-11-15 |
| Stoppen met de sessie | Sluit ik een sessie of haar tab, vervang ik haar door een andere soort of gaat ze naar de laptop, dan stopt Jera de poorten en sluit het de agent-browsers die ze startte, ook wat los van haar draait. Dat geldt voor elke soort. Stopt een sessie uit zichzelf, of sluit ik Jera, dan stopt Jera niets vanzelf: wat dan nog draait is van een gestopte sessie. Een server die een andere sessie ook gebruikt, gaat uit met de sessie die hem startte | 2026-12-24 |
| Wezen | Een server of agent-browser waarvan de sessie niet meer bestaat, noemt als sessie "sessie gestopt". In het kopje Poorten stopt Stop gestopte die poorten, in Browsers sluit Sluit gestopte die browsers. Wat uit een andere Jera komt die nog draait, zoals de test-Jera, telt niet als gestopt | 2026-12-24 |
| agent-browser, plaatje | In het paneel staat bij elke agent-browser een klein plaatje van wat die op dat moment toont | 2026-11-15 |
| Rechts van de terminal | Vervallen: het paneel met poorten en agent-browser staat niet meer onder git maar rechtsonder, zie Paneel. Rechts van de terminal staat alleen het git-paneel (`stijl/server/`) | 2026-11-15 |
| Artifacts | De artifacts die een sessie publiceerde staan in het paneel met poorten en agent-browser, onder het kopje Artifacts: per regel de titel, de sessie en de knop Openen, die het artifact in Safari opent. Alleen gepubliceerd telt mee, niet wat een sessie las; een nieuwe versie telt niet opnieuw en wat de sessie verwijderde is weg. Van Claude Code en Codex leest Jera titel en link uit het gesprek, ook als ze publiceren met de MCP-server claude-artifacts; van Gebo uit zijn database, alleen met een link die buiten Gebo opent. Bij Antigravity zijn het de bestanden die het zelf een artifact noemt, zoals `walkthrough.md`; Openen toont ze in Documenten. Een terminal heeft er geen. Gekozen uit vier, `stijl/artifacts/` | 2026-11-15 |
| Startcommando | Jera start elke sessie via mijn eigen shell met `claude`. Het is één vast commando, op één plek aan te passen | 2026-11-14 |
| Andere sessies | Een klik op de + van een map start Claude Code; dat blijft de standaard. Een twee-vingerklik op de + biedt `claude code`, `terminal`, `codex`, `antigravity` en `gebo`, elk met het teken van zijn merk: die starten in die map Claude Code, mijn eigen shell, Codex (`codex`), Antigravity (`agy`) of Gebo (`gebo`), mijn fork van OpenCode met een eigen naam en logo. Een twee-vingerklik op een sessie biedt de vier andere soorten zolang ik er niets in typte: de gekozen soort komt in de plaats van die sessie, op dezelfde plek in de lijst. Zo'n sessie heet naar haar soort tot het programma haar een naam geeft. Het model van Gebo kies ik in Gebo zelf (`/models`), dat het onthoudt voor de volgende sessie | 2026-12-21 |
| Status van andere sessies | Codex, Antigravity en Gebo melden hun status zelf met de stuurcode OSC 7501; Jera leest die uit de uitvoer van hun terminal en toont bezig, wacht op antwoord, wacht op toestemming, net klaar of idle. Niet ingelogd bij Antigravity is wacht op toestemming. Een Codex die de code niet stuurt (voor 0.172.0) leest Jera uit zijn titel; daarin is een vraag niet te onderscheiden van toestemming. De naam van een Codex-sessie komt uit de titel, die van een Gebo-sessie ook (`Gebo \| naam`). Antigravity zet zijn titel alleen met een `title`-commando; Jera geeft dat bij de start mee met `--settings`. Een nieuw gesprek krijgt zijn naam vanaf Antigravity 1.5.28. Een terminal staat op idle. Agents zijn er alleen voor Claude Code; oude sessies, poorten, agent-browsers en artifacts voor elke soort. De metingen staan in `research/osc-7501.md`, `research/codex-antigravity.md` en `research/opencode.md`; OpenCode gemeten met 2.6.6. Een subagent van Gebo verandert de status van de sessie niet, en Gebo vraagt alleen om toestemming als een regel in zijn instellingen dat zegt | 2026-12-21 |
| Status van Claude Code, vangnet | Het sessiebestand blijft de bron voor de status van een Claude-sessie. Vindt Jera dat bestand niet, dan telt wat Claude Code zelf meldt met OSC 7501 | 2026-12-01 |
| Paneel | Onderaan, rechts van de linkerkolom, staat een rij met een teller: poorten, browsers en artifacts van het project in de actieve tab. Een soort met 0 staat er niet. Een klik opent het paneel als lade boven de teller, over de terminal, tegen de rechterrand. Vervangt de knop in de tabbalk. Gekozen op het bord in `stijl/server/` | 2026-11-15 |
| Render | Per service van het project: de naam, de link naar de live app, de deploystatus en de commit die live staat. Een klik op een mislukte deploy opent de logs bij Render in Safari. Jera koppelt een service aan een tab via de repo | 2026-11-14 |
| Render, plek | Een smalle regel boven de terminal | 2026-11-14 |
| Eerste versie | Tabs, de sessielijst met status, één terminal, Bestanden, Render en het git-paneel | 2026-11-14 |
| Git | Een smal git-paneel per repo. De logica staat vast en staat in `app/src/git/` en `app/src/gitpaneel/` | 2026-11-14 |
| Git, plek | Rechts naast de terminal, als paneel dat open en dicht klapt. Het wisselt mee met de tab | 2026-11-14 |
| Thema | Een donker en een licht thema | 2026-11-14 |
| Uiterlijk, grond | Bijna zwart, één vlak, met lijnen van 1 px tussen de panelen. De terminal heeft dezelfde grond. De waarden staan in `stijl/design-system/tokens.json` | 2026-11-14 |
| Uiterlijk, tab | Een vlak in de titelbalk, met een streep boven de actieve tab | 2026-11-14 |
| Uiterlijk, status | Een icoon per sessie, zonder woorden: bezig is een groen draaiend boogje, wacht op antwoord een geel vraagteken, wacht op toestemming een rood slot, net klaar een groen vinkje, idle een grijs streepje | 2026-11-14 |
| Uiterlijk, letter | JetBrains Mono overal, 12.5 px | 2026-11-14 |
| Uiterlijk, accent | Lichtblauw `#a8d5e5` in donker, groen `#0a6b4b` in licht; de waarden staan in `stijl/design-system/tokens.json`. Vervangt groen in allebei | 2026-11-15 |
| Uiterlijk, vorm | Rechte hoeken | 2026-11-14 |
| Uiterlijk, dichtheid | Rijen van 26 px | 2026-11-14 |
| Uiterlijk, sessieregel | Het icoon voor de titel. De gekozen sessie is een vlak met een streep in accent links | 2026-11-14 |
| Uiterlijk, schakelaar | Kleine letters, met een streep onder de actieve stand | 2026-11-14 |
| Uiterlijk, Render-regel | Per service een icoon (groen vinkje of rood kruis) en de naam. Een klik op de naam opent de app | 2026-11-14 |
| Uiterlijk, overige onderdelen | Knop, bestandsboom, de regel in het blok oud, het paneel met poorten, de dialoog en het lege scherm zijn gekozen zoals ze in het design system staan | 2026-11-14 |
| Uiterlijk, bestandsiconen | In de bestandsboom staat links van de naam een icoon in kleur: voor bestanden de iconen van GitLab, voor mappen die van Catppuccin. Gekozen uit 25 pakketten | 2026-11-14 |
| Iconen, keuze | In de menubalk, onder Jera › Iconen, kies ik tussen Kleur (GitLab en Catppuccin) en Zwartwit (lijniconen uit Lucide en Catppuccin en een paar eigen tekeningen, in één kleur). Zwartwit is de standaard. Jera onthoudt de keuze | 2026-11-14 |
| Tab in de terminal | Tab en Shift-Tab gaan naar de sessie, niet naar het volgende onderdeel van het venster | 2026-11-15 |
| Git, branchnamen | De branchnamen staan boven de lijnen, getrapt: elke naam op een eigen regel | 2026-11-14 |
| Git, stijl | Kaal: een bolletje per commit (een groep is een bolletje met het aantal), het eindpunt van een branch is een vierkantje, gevuld als het de map van de tab is. Eén enkele lijn per branch; een branch splitst af met een rechte hoek. Geen datumkolom: de dag en het moment van ophalen staan rechts op hun lijn. | 2026-11-15 |
| Git, merge | Een merge gaat haaks van de branch af en draait met een bocht de lijn in waar hij in ging, precies op de merge. Een gemergde branch loopt van zijn aftakpunt tot zijn merge; een squash-merge telt ook. Geen PR-nummers | 2026-11-15 |
| Git, stand op GitHub | Een wolkje op de lijn waar GitHub staat; het stuk dat nog niet gepusht is, is gestreept; wat alleen op GitHub staat is vaag gestippeld met vage bolletjes. Loopt een branch gelijk met GitHub, dan staat er niets bij. Geen lijn over alle branches: pushen gaat per branch | 2026-11-15 |
| Git, acties per branch | Een klik op de naam of het vierkantje van een branch opent zijn menu, met alleen wat daar kan: `commit n` (opent de commit view), `push ↑n` (pas als er niets te halen is), `update ↓n`, `checkout` en, bij een gemergde branch, `verwijder` (hier en op GitHub). Het menu van de hoofdbranch heeft ook `opruimen`: alle gemergde branches in één keer weg. | 2026-11-15 |
| Git, update alles | Rechtsboven in de kop van het git-paneel staat de knop `update alles`, naast die van de agents, alleen als er een branch is waarvoor het menu `update` toont. Een klik haalt op bij origin en doet dan `update` op elke branch waarvoor dat kan. Mislukt er een, dan gaat het door met de rest; de melding noemt de eerste die mislukte en hoeveel er nog meer zijn. Een branch die aan beide kanten verder is en nergens uitgecheckt staat, blijft zoals hij is. Geen rem als Claude bezig is, net als bij `update` per branch | 2026-12-21 |
| Git, scrollen | De graaf in het git-paneel scrollt naar beneden, tot de eerste commit. De kop met de namen en de knoppen blijft staan, en bovenaan staat steeds de dag die daar in beeld is. Het paneel leest eerst 150 oudere commits per branch, en leest verder zodra een doorlopende lijn in beeld ophoudt | 2026-12-21 |
| Git, wijzigingen | Wat nog niet gecommit is staat als open bolletje boven het eindpunt van zijn branch, met het aantal bestanden; nieuwe bestanden tellen mee. Een klik erop opent de commit view | 2026-11-15 |
| Git, commit view | Commit opent de commit view op de plek van de graaf, in dezelfde kolom. Bovenaan de branch, het aantal bestanden en een kruis. Daaronder de bestanden die nog niet gecommit zijn, elk met een vinkje (aan bij het openen), de soort (M, A, D of R), de naam en de map. Onderaan het bericht, dat Claude voorstelt voor de bestanden met een vinkje, en `commit` en `commit en push`. Alleen wat een vinkje heeft gaat mee; de rest blijft als wijziging staan. Enter commit, Shift+Enter is een nieuwe regel, Escape of het kruis gaat terug naar de graaf. `commit en push` staat er alleen als de repo op GitHub staat en er niets te halen is. Gekozen uit het git-paneel, een groter menu bij de klik en een eigen venster | 2026-11-15 |
| Git, checkout | Wat in de map niet gecommit is, blijft geparkeerd bij zijn branch (`git stash`, bericht `jera refs/heads/<branch>`) en komt terug bij een checkout terug. Geen checkout zolang Claude in de repo bezig is. Gekozen uit parkeren, meenemen, eerst committen en een nieuwe tab | 2026-11-15 |
| Git, inklappen | De knop git in de Render-regel klapt het paneel in en uit. Bij het openen van Jera is het ingeklapt | 2026-11-14 |
| Panelen, breedte | De linkerkolom en het git-paneel maak ik smaller en breder door de lijn ernaast te verslepen. Er blijft altijd 240 px over voor de terminal. De kolom gaat tot 200 px. Het git-paneel gaat tot 230 px. De graaf houdt daarin zijn eigen breedte: wat niet past schuift achter de rechterrand, en opzij scrollen brengt het in beeld. De dagen, het moment van ophalen en de knoppen in de kop blijven aan de rechterrand staan, op een vlak in `bg`. Tot ik eraan sleep is de kolom 290 px en het git-paneel zo breed als zijn namen vragen. Jera onthoudt de breedtes, voor alle projecten samen | 2026-12-21 |
| Git, ophalen | Het paneel haalt zelf op bij GitHub, bij openen en elke 5 minuten zolang het open is | 2026-11-15 |
| Documenten in een externe app | Vervallen: sinds 2026-11-15 opent Jera de soorten onder Bestand openen zelf, in Documenten | 2026-11-14 |
| Openen | `+ map` en ⌘O openen het scherm Openen. Het hangt direct onder de tab `+ map`, tegen de titelbalk aan. Bovenaan `open` (met een mapicoon, opent de mapkeuze van macOS) en `clone repository` (met het icoon van git), daaronder het zoekveld en de mappen die ik het laatst in Jera opende. Typen filtert op de naam en kiest de eerste die past, pijltjes en Enter kiezen. Zonder tabs staat Openen open | 2026-11-15 |
| Openen, per regel | Eén kolom: de naam, en klein eronder het pad. Staat het project al als tab open, dan springt kiezen naar die tab | 2026-11-15 |
| Openen, klonen | `clone repository` toont onder het zoekveld mijn repo's op GitHub in plaats van de recente mappen. Jera kloont de gekozen repo in een map die ik elke keer kies, en start er daarna een sessie. Escape of nog een klik op `clone repository` gaat terug | 2026-11-15 |
| Tab zonder sessies | Stopt de laatste sessie van een tab, dan blijft de tab open. Op de plek van de terminal staat "Geen sessies." met de knop Sessie starten, die een sessie start in de hoofdmap. Bestanden en het blok oud werken gewoon. Alleen het kruisje sluit een tab | 2026-11-15 |
| Nieuw project | Alleen met ⌘N en in de menubalk: ik typ een naam en kies daarna de map waarin het komt. Jera maakt de map, doet `git init` en start een sessie. Alleen lokaal | 2026-11-15 |
| Op GitHub | Heeft een repo geen remote, dan toont het git-paneel de eigenaar (een klik wisselt) en de knop Op GitHub. Die maakt een privé repo en zet de code erop | 2026-11-15 |
| Naam | Jera, naar de rune ᛃ voor oogst: een knipoog naar Hidden Harvest. Het teken is het icoon van de app | 2026-11-15 |
| Taal | Nederlands en Engels. In de menubalk, onder Jera › Taal, kies ik tussen Nederlands en English. Zonder keuze volgt Jera de eerste taal van macOS: Nederlands als die Nederlands is, anders Engels | 2026-11-15 |
| Icoon | Het teken ᛃ met rechte uiteinden. Donker: wit `#F4F5F0` op het groen van Hidden Harvest `#1D3A2A`. Licht: omgekeerd. Staat in `stijl/icoon/`. In het Dock wisselt het mee met macOS; links in de titelbalk, in de tab van de Jera-sessie, staat het teken in `ink` | 2026-11-15 |
| Git, teken op de merge | Waar een branch een lijn in gaat staat een ruit in de kleur van de branch die binnenkomt, in plaats van het bolletje: 8 px van punt tot punt. Is de merge het eindpunt van de lijn, dan staat dezelfde ruit in het vierkant. De bocht en de lijnen blijven. Gekozen uit drie, `stijl/pr-en-kolom/` | 2026-11-20 |
| Uiterlijk, linkerkolom | De linkerkolom heeft het vlak `bar`, zoals de titelbalk; de lijn van 1 px ernaast blijft. Zo staat ze los van de terminal. Voor de kolom vervangt dit "één vlak" uit Uiterlijk, grond. Gekozen uit drie, `stijl/pr-en-kolom/` | 2026-11-20 |
| Jera-sessie | Een Claude-sessie in mijn thuismap, voor de hele computer, los van de projecten. Haar vaste tab is de eerste in de rij met projecttabs: het teken ᛃ en de status van de sessie, met de tooltip `kernel`. De rij begint op de lijn van de linkerkolom, boven de terminal; boven de linkerkolom staat geen tab. Een klik start de sessie, of gaat naar haar tab als ze al draait. De tab heeft geen aantal en geen kruisje, en de thuismap staat niet bij de recente mappen in Openen. Het blok oud toont daar alleen de sessies uit de thuismap zelf | 2026-12-21 |
| Git, zijtak | Een branch is een zijtakje van zijn basis: van de commit waar hij de basis verliet tot zijn eindpunt, met alleen zijn eigen commits. Dat blijft zo als hij de basis tussendoor in zich opnam en als er een andere branch aan hangt. Een vaste branch en een branch zonder basis lopen door tot onderaan. Is het eindpunt de merge van de basis, dan komt de bocht daar aan, met de ruit in het vierkant. De tests staan in `app/src/gitpaneel/tests.rs` | 2026-11-20 |
| Delen en updates | Alleen voor Macs met Apple Silicon. De builds staan openbaar bij GitHub Releases van `wiebe-dejong/Jera`. Geen ontwikkelaarscertificaat van Apple: `app/bundel.sh` ondertekent Jera.app met een eigen certificaat met de naam `Jera`, en installeren gaat met één terminalcommando. Het pakket van een release is daarnaast ondertekend met een eigen sleutel, die de updater controleert tegen `app/update.pub`. Uitbrengen gaat met `app/uitbrengen.sh`. Wanneer de update op zijn plek gaat, staat onder Update | 2026-12-02 |
| Alleen deze Mac | Jera toont de sessies van deze Mac. De wisselaar naar een andere computer is weg; het enige wat naar een andere computer gaat is Naar laptop | 2026-12-07 |
| Naar laptop | Voor een lange opdracht: `naar remote` in het menu van een Claude-sessie in een repo brengt haar naar een tweede Mac die altijd aanstaat, `haal terug` haalt haar terug. Mee gaan het gesprek, de commits van de branch en wat nog niet gecommit is; niet mee gaan wat git negeert en `.env`-bestanden. Was Claude bezig, dan gaat hij daar vanzelf verder. De sessie blijft in de lijst, met een wereldbol in de kleur van de lijn, ook na een herstart van Jera; een klik kijkt mee, en met Remote Control staat ze in de Claude-app als `jera-<project>`. Elk project heeft een vaste werkmap in de map uit `laptop_map`; de eerste keer vraagt Claude Code daar of ik haar vertrouw, en dat antwoord geef ik zelf. Terug komt het werk in dezelfde map, of in een branch `laptop/…` als hier intussen iets veranderde. Wat git negeert blijft op de laptop staan. Stoppen kan pas na terughalen. De laptop staat als `laptop` in `instellingen.json`; zonder is er geen knop. Wat er verder in te stellen is, staat onder Naar laptop, plekken | 2026-12-07 |

Het design system staat in `stijl/design-system/`: de tokens en een voorbeeld per onderdeel. De feiten bij de stack en de terminal staan in `research/native.md`. De sessiestatus leest Jera uit het sessiebestand van Claude Code; de meting staat in `research/sessies.md`.

### Keuzes van 2026-12-25

Gemaakt bij het klaarmaken van Jera voor anderen. Ik heb ze nog niet nagekeken: ze gelden, tot ik er een verander.

| Onderwerp | Keuze | Datum |
|---|---|---|
| Eerste start | Het gewone venster opent meteen. Ontbreekt er iets, dan staat op de plek van de terminal per ding een regel met naam, staat en een knop: Claude Code, login, git, project. De lijst kijkt zelf of iets klaar is en verdwijnt. `gh` staat er niet in, maar meldt zich waar ik kloon. Wie alles al heeft, ziet de lijst nooit. Jera zoekt de programma's via de eigen shell, controleert git zonder het installatievenster van macOS te openen, toont "bezig" tijdens het installeren en laat mij altijd toch door. Niet gekozen: een installatiescherm in stappen, en alles pas melden op de plek zelf | 2026-12-25 |
| Update | Het venster opent meteen. Jera haalt de update op de achtergrond op en controleert hem. Een regel zegt dat hij klaarstaat, met een knop om te herstarten; zonder klik gaat hij bij de volgende start op zijn plek, voor het venster opent. Zijn er sessies bezig, dan vraagt de knop het eerst, met het aantal. De vorige versie blijft bewaard, en Jera gaat terug als de nieuwe niet start. Niet gekozen: wachten met een voortgangsvenster, en plaatsen bij het afsluiten | 2026-12-25 |
| Logboek | In het logboek staan tijd, versie, onderdeel en de foutmelding van git, gh of het systeem, met de thuismap als `~` en zonder tokens en wachtwoorden. Nooit terminaltekst, bestandsinhoud, titels of prompts. Bij het melden van een probleem worden ook projectnamen, remotes, branches, de gebruikersnaam en mailadressen vervangen; ik zie en bewerk de tekst en plaats hem zelf. Niet gekozen: alleen foutcodes, en paden laten staan bij het delen | 2026-12-25 |
| Meldingen | Standaard een melding als een sessie op antwoord of toestemming wacht en Jera niet vooraan staat. In het menu: uit, wachten, ook klaar. Eén keer per keer wachten, zonder geluid; een klik opent de sessie, en de melding verdwijnt als het wachten voorbij is. macOS vraagt pas om toestemming bij de eerste echte melding. In de melding staan het project, de naam van elke sessie en haar staat, verder geen inhoud. Niet gekozen: zonder keuze in het menu, een melding bij elke wissel, en alleen tellen hoeveel sessies er wachten of klaar zijn | 2026-12-27 |
| Eerste start, programma's | Codex, Antigravity en Gebo staan in het menu van de + en van een sessie als Jera ze op deze Mac vindt. Claude Code en een terminal staan er altijd | 2026-12-25 |
| Update, terugvallen | Het pakket telt pas als de handtekening klopt, ook over de naam van het bestand, en de nieuwe build zijn eigen versie noemt. Een venster dat drie seconden open staat, is goed. Na twee starts zonder venster komt de vorige versie terug en slaat Jera de nieuwe over. Mag Jera niet in zijn eigen map schrijven, dan biedt de regel `kopieer installatiecommando`. Een debug-build en een Jera met `JERA_GEGEVENS` werken zichzelf niet bij | 2026-12-25 |
| Probleem melden | In het menu Help, in een eigen venster. `Open GitHub` opent een leeg meldformulier: de tekst gaat er niet vanzelf heen. Het logboek is daar ook te openen en te wissen | 2026-12-25 |
| Wat misging | Een fout zonder eigen plek in beeld is een regel onderaan het venster, met de knop die erbij hoort. Hooguit drie tegelijk; hij blijft staan tot het kruis | 2026-12-25 |
| Stoppen | De vraag uit Afsluiten komt bij ⌘Q, het Dock, uitloggen en het sluiten van het venster. Ook een sessie die op mij wacht telt mee, een terminal waarin nog iets loopt en een Claude-sessie met een commando op de achtergrond. Een sessie op de laptop telt niet: die loopt daar door | 2026-12-25 |
| Eén Jera per gegevensmap | Een tweede start geeft zijn mappen door aan de Jera die al draait en stopt. Twee tegelijk schreven over elkaars sessies heen | 2026-12-25 |
| Gegevensmap | `JERA_GEGEVENS` met een absoluut pad verlegt hem, in elke build. Een relatief pad weigert Jera, zodat een tikfout nooit bij de echte gegevens uitkomt. Een bestand dat niet te lezen is, wordt opzij gezet en niet overschreven | 2026-12-25 |
| Map van Claude Code | Staat `CLAUDE_CONFIG_DIR` in de omgeving of in mijn shell, dan leest Jera daar in plaats van in `~/.claude` | 2026-12-25 |
| Tweede terminal | Elke helft heeft een kop met de status, de titel en een kruis. De lijn ertussen versleep ik, elke helft blijft minstens 240 px. Het paar en de verdeling komen terug na een herstart | 2026-12-25 |
| Overnemen, wanneer | Een sessie van buiten staat in de lijst als haar map bij een open tab hoort. Draait ze in een andere Jera of zonder terminal, dan staat er geen knop. Sluit ze na tien seconden niet, dan neemt Jera haar niet over | 2026-12-25 |
| Render, sleutel | De API-sleutel geef ik onder Jera › Render-sleutel…; hij staat in de sleutelhanger van macOS, via `/usr/bin/security`. Andere programma's van dezelfde gebruiker kunnen hem daardoor zonder vraag lezen. Zelf de sleutelhanger aanspreken is strenger, maar zonder certificaat van Apple vraagt macOS dan na elke update opnieuw om toestemming. Zonder sleutel is er geen verkeer met Render | 2026-12-25 |
| Render, status | Is een deploy bezig, dan draait het boogje. Een gepauzeerde service of een status die niet zeker is, is een streepje. De commit die live staat, staat onder de muis | 2026-12-25 |
| Terminal, einde | Stopt een programma met een fout, of start het niet, dan blijft de uitvoer staan met `opnieuw` en `sluiten`. Een sessie die ik zelf afsluit, gaat meteen weg | 2026-12-25 |
| Terminal, zoeken en grootte | ⌘F zoekt in de geschiedenis. ⌘+ en ⌘- maken de letter van elke terminal groter of kleiner, ⌘0 zet hem terug | 2026-12-25 |
| Terminal, klembord | Een programma mag op het klembord schrijven (OSC 52), niet lezen | 2026-12-25 |
| Openen start niets | Een klik op een bestand voert het nooit uit. Een script, programma of app toont Jera in Finder, ook vanuit Bestanden, waar het eerst wel startte. Een link in markdown opent alleen een website, een mailadres of een bestand | 2026-12-25 |
| Openen, adres | Bij `clone repository` plak ik ook een https- of ssh-adres; dat kloont zonder `gh`. Ontbreekt `gh` of is het uitgelogd, dan staat er een knop die dat oplost | 2026-12-25 |
| Git, vreemde repo | Kan de config van een repo programma's starten, zoals een filter of een eigen ssh-commando, dan leest het git-paneel hem pas na `Vertrouw`. Is de map al vertrouwd in Claude Code, dan leest het meteen. Jera onthoudt `Vertrouw` niet na een herstart | 2026-12-25 |
| Git, staten | Waar geen graaf kan staan of eerst iets anders moet, zegt het paneel wat er is, met één knop voor de volgende stap: git ontbreekt, geen git, nog geen commits, los van een branch, een merge of rebase die bezig is, en geparkeerd werk zonder branch. Een fout toont wat git zei, met `Opnieuw`, `Melding` en `Kopieer` | 2026-12-25 |
| Git, veel branches | De laatste veertien staan er, en altijd de hoofdbranch en wat uitgecheckt is; de rest komt met de knop `meer` | 2026-12-25 |
| Git, geparkeerd werk | Wisselde ik zelf van branch, dan komt wat Jera parkeerde niet vanzelf terug. Het menu van die branch heeft dan `zet terug`, met het aantal bestanden | 2026-12-25 |
| Git, commitbericht | Of Claude het bericht vanzelf schrijft, staat onder Jera › Claude schrijft commitberichten; standaard wel. Anders is er een knop. Hij krijgt de wijzigingen van de bestanden met een vinkje, zonder de inhoud van bestanden met geheimen en met sleutels als `***`. Werkte een Gebo-sessie in deze map zonder internet, dan staat er `lokaal` en schrijft Claude alleen na een klik op de knop | 2026-12-28 |
| Naar laptop, plekken | Met de hand in `instellingen.json`: `laptop_tmux` is het pad van tmux daar (zonder: `/opt/homebrew/bin/tmux`), `laptop_map` de map voor de werkmappen, vanaf de thuismap daar (zonder: `jera-remote`, of de map van een eerdere versie als die er al is) | 2026-12-25 |
| Proefbeelden | Een build met `schermafdruk` haalt zijn venster niet naar voren en tekent zelf, zodat een beeld ook klopt als het scherm slaapt | 2026-12-25 |

### Indeling

Schakelaar op Sessies:

```
[ webshop  3 ]  [ jera  1 ]  [ + map ]
─────────────────────────────────────────────────────────────────────────────────────────────
 [ Sessies ]  Bestanden           │ ● api  api.onrender.com    ● web  web.onrender.com        git
 webshop/                    [+]   │──────────────────────────────────────┬─────────────────
   ● kpi cards            bezig    │                                      │
   ● bug       wacht op antwoord   │   terminal van de gekozen sessie     │   git-paneel
 frontend/                   [+]   │                                      │   (open of dicht)
   ● testing environment  net klaar│                                      │
 ▸ oud  3                          │                      poorten 4 │ browsers 1 │ artifacts 2
```

Schakelaar op Bestanden:

```
  Sessies •  [ Bestanden ]         │
 ▸ backend/                  [+]   │
 ▾ frontend/                 [+]   │
   ▸ components/             [+]   │      terminal van de gekozen sessie
     package.json                  │
     README.md                     │
 ▸ docs/                     [+]   │
   render.yaml                     │
```

Schakelaar op Sessies, met het blok oud open en de lade open:

```
 [ Sessies ]  Bestanden                 │                                          git
 webshop/                          [+]  │                    ┌──────────────────────────────┐
   ● kpi cards                          │      terminal      │ Poorten                      │
                                        │                    │ 3000  next dev   kpi cards   │
────────────────────────────────────────│                    │ Browsers                     │
 ▾ oud  3                               │                    │ localhost:3000   kpi cards   │
 gisteren                            ▾  │                    │ Artifacts                    │
   supabase migratie                    │                    │ KPI-kaarten      kpi cards   │
 11 nov                              ▾  │                    └──────────────────────────────┘
   login flow                           │                      poorten 1 │ browsers 1 │ artifacts 1
```

## Open

- **Render:** later misschien: logs en belasting in Jera zelf, en knoppen om te deployen of te herstarten.
