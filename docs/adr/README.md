# Besluiten in de code

Waarom de code is zoals ze is: redenen, grenzen, metingen en vormen van andere programma's die de code zelf niet laat zien. Wat Jera voor de gebruiker doet, staat in [`SPEC.md`](../../SPEC.md).

De eerste besluiten komen uit het commentaar dat op 2026-12-27 uit de code ging. Een nieuw besluit komt bij de ADR over dat onderwerp, of krijgt het volgende nummer en een regel hieronder.

## Terminal en sessies

- [0001 De stand van Claude Code uit zijn eigen bestanden lezen](0001-claude-code-bestanden-lezen.md)
- [0002 Databases van andere programma's alleen lezen, en fouten daarin opvangen](0002-databases-van-andere-programmas-lezen.md)
- [0003 De map van Claude Code op de achtergrond aan de eigen shell vragen](0003-de-eigen-shell-om-een-map-vragen.md)
- [0004 De pty blijven uitlezen tot het programma weg is](0004-de-pty-uitlezen-tot-het-programma-weg-is.md)
- [0005 De terminal zelf tekenen, per cel en op hele pixels](0005-de-terminal-zelf-tekenen.md)
- [0006 Sessies starten via de eigen shell, met een regel na het commando](0006-sessies-starten-via-de-eigen-shell.md)
- [0007 Een sessie van buiten alleen stoppen als het nog hetzelfde proces is](0007-sessies-van-buiten-veilig-overnemen.md)
- [0008 De stand en het gesprek uit OSC 7501 en de titel halen](0008-stand-en-gesprek-uit-de-terminal.md)
- [0009 Toetsen en muis sturen volgens xterm, tekst via macOS](0009-toetsen-en-muis-volgens-xterm.md)
- [0010 Een programma in de terminal krijgt geen klembord, getypte invoer of willekeurige app](0010-wat-een-programma-in-de-terminal-niet-mag.md)

## Git

- [0011 Een branch gaat alleen weg als er niets verloren gaat](0011-git-branch-verwijderen.md)
- [0012 Een checkout parkeert niet-gecommit werk in git stash en gooit niets weg](0012-git-checkout-parkeert-in-stash.md)
- [0013 Een commit neemt precies de gekozen bestanden mee](0013-git-commit-alleen-gekozen.md)
- [0014 Claude schrijft het commitbericht zonder geheimen en buiten de repo](0014-git-commitbericht-claude.md)
- [0015 Git draait zonder vragen, met een tijdslimiet en in een eigen procesgroep](0015-git-draaien-zonder-hangen.md)
- [0016 Jera herkent een gemergde branch uit de commits, zonder gh](0016-git-gemerged-herkennen.md)
- [0017 De indeling van de graaf volgt vaste regels](0017-git-graaf-indeling.md)
- [0018 De commits staan in het geheugen en worden alleen aangevuld](0018-git-lezen-in-het-geheugen.md)
- [0019 Ophalen en updaten overschrijven geen eigen werk](0019-git-ophalen-en-updaten.md)
- [0020 Het git-paneel houdt rekening met Claude, focus en vreemde invoer](0020-git-paneel-bediening.md)
- [0021 Jera leest een vreemde repo pas als hij geen programma's kan starten](0021-git-vreemde-repo-vertrouwen.md)

## Venster en toetsenbord

- [0022 Jera vangt zelf op dat macOS de app stopt](0022-afsluiten-en-bewaren.md)
- [0023 Wanneer Jera opnieuw kijkt wat er ontbreekt](0023-eerste-start-nakijken.md)
- [0024 De focus is altijd ergens, en wat bovenop ligt houdt hem](0024-focus-en-wat-erover-ligt.md)
- [0025 Wat GPUI in deze beurt niet kan, wacht tot erna](0025-gpui-volgorde.md)
- [0026 Jera zoekt de hoofdmap van een repo zelf, zonder git te starten](0026-hoofdmap-van-een-tab.md)
- [0027 Kleine afspraken over maten en plek in het venster](0027-maten-in-het-venster.md)
- [0028 De stand van Render is eerlijk, en een oud antwoord telt niet](0028-render-lezen-en-sleutel.md)
- [0029 Opruimen raakt alleen wat van de sessie is, en mist niets](0029-sessies-stoppen-en-wisselen.md)
- [0030 Elk programma start zo dat het met de sessie stopt en leesbaar blijft](0030-startcommando-per-soort.md)
- [0031 Welke bron de status van een sessie bepaalt](0031-status-van-een-sessie.md)
- [0032 Tab gaat van lijst naar lijst, de pijlen gaan erdoorheen](0032-toetsenbord-door-lijsten.md)
- [0033 Bewegen en lezen kosten zo min mogelijk](0033-zuinig-lezen-en-tekenen.md)

## Systeem, opslag en meldingen

- [0034 Jera schrijft bestanden in één keer en gooit een kapot bestand niet weg](0034-bestanden-veilig-bewaren.md)
- [0035 Een crash laat een spoor achter zonder inhoud van de terminal](0035-crash-en-panic.md)
- [0036 Er draait één Jera per gegevensmap](0036-een-jera-per-gegevensmap.md)
- [0037 Het hoofdvenster vangt op wat GPUI en macOS niet doorgeven](0037-hoofdvenster-en-menubalk.md)
- [0038 Het logboek en een melding bevatten geen geheimen en geen namen](0038-logboek-en-melding-zonder-geheimen.md)
- [0039 Een melding komt één keer per keer wachten en alleen uit een app-bundel](0039-meldingen-van-macos.md)
- [0040 Een sessie verhuist over ssh zonder werk te verliezen](0040-naar-laptop-en-terug.md)
- [0041 Een poort hoort bij de sessie die hem startte, via de omgeving van het proces](0041-poort-hoort-bij-een-sessie.md)
- [0042 Jera vraagt poorten en processen rechtstreeks aan macOS](0042-processen-en-poorten-via-macos.md)
- [0043 De sleutel van Render blijft in de sleutelhanger en gaat alleen naar Render](0043-render-en-de-sleutel.md)
- [0044 Een gesprek-id uit sessies.json wordt eerst gecontroleerd](0044-sessies-na-een-herstart.md)
- [0045 Jera vindt programma's via de eigen shell en start nooit het nepprogramma git](0045-shell-en-programmas-vinden.md)

## Starten, updaten, Documenten en testhulp

- [0046 Bestandsacties overschrijven niets](0046-bestanden-kopieren-en-hernoemen.md)
- [0047 Documenten gooit nooit ongevraagd tekst weg](0047-documenten-bewaren-zonder-verlies.md)
- [0048 Documenten leest grote en kapotte bestanden zonder vast te lopen](0048-documenten-lezen-en-tekenen.md)
- [0049 Een klik op een bestand voert nooit iets uit](0049-een-klik-op-een-bestand-voert-niets-uit.md)
- [0050 De focus blijft waar ik bezig was](0050-focus-en-toetsenbord.md)
- [0051 Klonen kan geen vlag krijgen en blijft niet hangen](0051-klonen-kan-niets-vragen-of-starten.md)
- [0052 Menu, thema en taal volgen de regels van macOS en GPUI](0052-menu-instellingen-en-weergave.md)
- [0053 De start van Jera heeft een vaste volgorde](0053-starten-en-gegevensmap.md)
- [0054 De testhulp en de metingen tekenen het venster zelf](0054-testhulp-en-metingen-tekenen-zelf.md)
- [0055 De stappen en variabelen van de testhulp](0055-testhulp-stappen.md)
- [0056 De updater vertrouwt alleen een pakket dat hij zelf controleerde](0056-updater-ophalen-en-controleren.md)
- [0057 De updater wisselt de app voor het venster opent en kan altijd terug](0057-updater-plaatsen-en-terugvallen.md)

## Bouwen, uitbrengen en proeven

- [0058 Jera.app bouwen en ondertekenen](0058-jera-app-bouwen.md)
- [0059 Pakketten, licenties en controles](0059-pakketten-en-controles.md)
- [0060 De proefomgeving, de metingen en de film](0060-proefomgeving-en-metingen.md)
- [0061 Uitbrengen, installeren en verwijderen](0061-uitbrengen-en-installeren.md)
