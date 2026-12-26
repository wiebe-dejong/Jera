Het overzicht van de branches van de repo, rechts naast de terminal.

**Status:** gekozen op het keuzebord.

Geef de branches met hun commits, de dagen, en het moment waarop voor het laatst is opgehaald.

- De branchnamen staan boven de lijnen, getrapt: elke naam op een eigen regel in `branchnaam`, de hoofdbranch bovenaan, in de kleur van zijn lijn.
- Van elke naam loopt een dunne lijn naar het punt van de branch.
- Er is geen datumkolom. Elke dag begint met een lijn in `line`; de naam van de dag staat rechts eronder in `klein` en `mute`. `opgehaald` met het tijdstip staat rechts op een gestippelde lijn in `line-strong`, in `warn` als het langer dan een dag geleden is.
- Alles is recht, net als de rest van Jera: een commit is een bolletje van 6 px, een groep van drie of meer commits hetzelfde bolletje met het aantal ernaast, het eindpunt van een branch een vierkant van 13 px, gevuld als het de map van de tab is. Een merge is een ruit in de kleur van de branch die binnenkomt: 8 px, op de lijn of in het vierkant als de merge het eindpunt is. Een branch splitst af met een rechte hoek. De lijnen zijn 1.5 px.
- Een lijn is vol als het stuk hier en op GitHub staat, gestreept als het nog niet gepusht is, en vaag gestippeld als het alleen op GitHub staat. Waar de branch op GitHub staat, staat een wolkje. Gekozen op het keuzebord GitHub-stand (`stijl/github-stand/`).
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
