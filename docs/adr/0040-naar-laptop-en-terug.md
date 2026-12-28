# Een sessie verhuist over ssh zonder werk te verliezen

## Context

Een Claude-sessie kan met haar gesprek en code naar een tweede Mac en weer terug. Ze mag niet op twee plekken verdergaan, en werk dat hier of daar veranderde mag niet verdwijnen. Een commando over ssh heeft minder toegang dan een gewone terminal.

## Besluit

- **Wat meegaat** (`laptop.rs`, `breng`): het gesprek en de code, ook wat niet gecommit is. Niet wat git negeert, en geen `.env`. Dit werkt alleen als `laptop` in `instellingen.json` de naam in ssh is. Elk project heeft op de laptop een vaste werkmap, want Claude Code vraagt per map om vertrouwen; zo is dat één keer per project. Zolang een sessie weg is, staat ze in `laptop.json` en heet haar gesprek hier `.jsonl.laptop`, zodat ze niet op twee plekken verdergaat.
- **Eén wijziging tegelijk** (`laptop.rs`, `wijzig`): twee sessies kunnen tegelijk verhuizen. Lezen, veranderen en schrijven van `laptop.json` gebeurt onder één slot, anders verdwijnt er een uit de lijst.
- **Een tmux die al draait** (`laptop.rs`, `eis_tmux`): een tmux-server die over ssh start, kan niet bij de login van Claude. Draait er geen, dan stopt Jera met een fout.
- **Het hele pad van tmux** (`laptop.rs`, `tmux`): een commando over ssh kent het PATH van de laptop niet. Het pad staat in `laptop_tmux`.
- **Plek van de werkmappen** (`laptop.rs`, `werkmap`): dat is `laptop_map`, vanaf de thuismap daar. Staat die niet in de instellingen, dan is het de map van eerdere versies als die er al is, en anders `STANDAARD`.
- **De foto** (`laptop.rs`, `FOTO`): legt de werkmap vast als commit op HEAD zonder de werkmap, de index of een branch te veranderen. Zonder `.env`, en zonder de worktrees die Claude in de map zet.
- **PATH voor een script hier** (`laptop.rs`, `path`): de map van git staat vooraan, want `/usr/bin/git` kan het nepprogramma van macOS zijn.
- **Stilstand, geen tijdslimiet** (`laptop.rs`, `STILSTAND`, `ONBEPERKT`): hoe lang een grote repo of een lang gesprek onderweg is, is vooraf niet te zeggen, dus een limiet op het geheel zou een kopie afbreken die nog loopt. Ssh stopt als de laptop een minuut niet antwoordt, en rsync als er twee minuten niets overkomt. Ook een script heeft geen limiet: halverwege afbreken laat een halve werkmap achter, terwijl het op de laptop kan doorlopen. Git dat alleen hier werkt heeft de limiet van een actie, `ACTIE`.
- **Alvast versturen** (`laptop.rs`, `voorbereid`): de code tot en met de laatste commit gaat al naar de laptop terwijl de sessie hier nog doorloopt.
- **Een bezette werkmap** (`laptop.rs`, `voorbereid`): is de werkmap bezet of van een ander project met dezelfde naam, dan krijgt ze een nummer erachter.
- **Mislukt wegbrengen** (`laptop.rs`, `breng`): de sessie is hier net gestopt. Lukt het niet, dan staat alles hier weer zoals het was.
- **Weggevallen bij het starten** (`laptop.rs`, `zet_over` en `draait`): valt ssh weg terwijl de sessie daar start, dan kan ze al draaien. Jera vraagt het na en zet het gesprek hier alleen terug als de laptop zegt dat ze er niet is. Draait ze, of komt er geen antwoord, dan geldt ze als weggebracht; meekijken koppelt weer als de lijn terug is.
- **De werkmap leegmaken mag** (`laptop.rs`, `klaarzetten`): dit wist branches en bestanden op de laptop. Dat kan alleen omdat het werk van de vorige keer al is teruggehaald. De map krijgt dezelfde branch en commit, met het werk dat niet gecommit was als wijzigingen.
- **Meekijken** (`laptop.rs`, `kijk_mee`): de terminal koppelt opnieuw als de lijn wegvalt. Draait de sessie op de laptop niet meer, dan gaat ze daar verder waar ze was.
- **Terug in de map of in een branch** (`laptop.rs`, `verwerk`): is hier intussen iets veranderd, dan komt het werk in een eigen branch en blijft de map zoals ze is. De branches van de laptop staan dan al onder `refs/jera/<naam>/heads`.
- **Een bestand dat hier al staat** (`laptop.rs`, `verwerk`): een nieuw bestand van de laptop botst ook met een bestand hier dat git negeert. Dan gaat het werk naar een branch.
- **Van foto naar foto** (`laptop.rs`, `verwerk`): git gaat van de foto van toen naar de foto van nu en raakt zo alleen aan wat op de laptop veranderde.
- **Eerst beslissen** (`laptop.rs`, `Terug::start`): staat het werk in een aparte branch, dan gaat Claude niet vanzelf verder. De gebruiker beslist eerst wat ermee gebeurt.
- **Geheugen dat niet terugkomt is een fout** (`laptop.rs`, `haal`): Jera vraagt eerst of er op de laptop een map `memory` is, want zonder die map mislukt rsync ook. Is ze er en lukt het kopiëren niet, dan stopt `haal`: de sessie blijft in `laptop.json` en haar werkmap bezet, en terughalen kan opnieuw. Anders wist de volgende keer wegbrengen het enige exemplaar.
- **Een `MEMORY.md` die niet te lezen is** (`laptop.rs`, `voeg_geheugen_toe`): blijft zoals hij is; Jera schrijft er niet overheen en geeft een fout.
- **Regels in `MEMORY.md`** (`laptop.rs`, `voeg_geheugen_toe`): een regel hoort bij een bestand. Staat dat bestand hier al in de lijst, dan blijft de regel van hier.

## Gevolgen

- Roep `klaarzetten` nooit aan voor een werkmap waarvan het werk nog niet terug is.
- Start tmux op de laptop niet over ssh.
- Een wijziging in `FOTO` geldt voor heen en terug.
