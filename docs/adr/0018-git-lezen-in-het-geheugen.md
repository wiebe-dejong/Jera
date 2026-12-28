# De commits staan in het geheugen en worden alleen aangevuld

## Context

Het paneel leest elke 20 seconden opnieuw. In een grote repo gaat het om tienduizenden commits.

## Besluit

- **Eén keer lezen** (`git/graaf.rs`, `Graaf`): git leest de commits in één keer. Vragen zoals waar een branch aftakte kosten daarna geen nieuw proces. Een commit verandert nooit, dus later komt er alleen bij wat nieuw is.
- **Opnieuw beginnen** (`git/graaf.rs`, `vul_aan`): bestaat een oud eindpunt niet meer, dan mislukt het aanvullen en leest de graaf alles opnieuw.
- **Merge-base op tijd begrensd** (`git/graaf.rs`, `nieuwste`): wat onder een andere gedeelde commit staat valt af. Het zoeken stopt bij commits die ouder zijn dan de oudste kandidaat.
- **Commits naast de wijzigingen** (`git/lezen.rs`, `Lezer::lees`): `git log` en `git status` zijn in een grote repo het traagst en hebben elkaar niet nodig, dus ze lopen tegelijk. In een repo met 20.000 commits duurt de eerste keer lezen zo ongeveer 280 ms in plaats van 335 ms (28 december 2026).
- **Lijnen bewaren** (`git/lezen.rs`, `Lezer::lees`): wat aan de map hangt verandert steeds, de lijnen alleen als er een branch verschoof. De refs samen zijn de sleutel.
- **Commits delen** (`git.rs`, `Branch`): `eigen`, `op_origin` en `oud` zijn een `Arc`, gedeeld met de `Lezer`, want in een grote repo zijn dit tienduizenden commits.
- **Twee per commit** (`git/lezen/lijnen.rs`, `op_hoofdlijn`): per commit bewaart Jera de eerste twee branches op wiens hoofdlijn hij staat. Staan er al twee, dan staan er eronder ook al twee en kan het lopen stoppen.
- **Basis van een branch na een merge** (`git/lezen/lijnen.rs`, `basis`): ging een gewone branch met een merge in een vaste op, dan is de merge-base de commit die erin ging. Kwam er langs een merge iets nieuwers binnen, dan ligt de merge-base niet op de hoofdlijn en valt die kandidaat af.
- **Geen kring** (`git/lezen/lijnen.rs`, `zonder_kring`; `gitpaneel/indeling.rs`, `doorlopend`): wijzen twee branches naar elkaar als basis, dan valt de latere terug op de hoofdbranch. `doorlopend` zet vooraf een antwoord neer, zodat het ook bij een kring nooit eindeloos doorgaat.
- **Submodule** (`git/lezen.rs`, `lees_worktrees`): bij een submodule noemt `git worktree list` de map met de gegevens en niet die met de bestanden. Voor de eerste worktree neemt Jera dan de hoofdmap van de bestanden.
- **Na een panic leeg** (`gitpaneel.rs`, `ververs`): Jera haalt de `Lezer` uit het slot en zet hem pas na het lezen terug. Na een panic klopt wat hij onthield misschien niet, dus dan begint hij leeg.
- **Wanneer lezen** (`gitpaneel.rs`, `ververs` en `VERVERS_LEEG`): met het paneel dicht alleen de eerste keer, zodat de branches klaarstaan, en na een actie. Zijn er nog geen branches, dan elke 3 s, want dan ben ik er net mee bezig.
- **Leesfouten** (`gitpaneel.rs`, `neem_over`): duurt het te lang of zit de repo even op slot, dan blijft de vorige graaf staan. Bij dezelfde fout blijft staan wat ik openklapte, en komt hij niet nog eens in het logboek.
- **Onleesbare worktree** (`git/lezen.rs`, `lees_worktrees`): alleen een fout in de eigen worktree is een fout van het paneel. Een andere toont geen wijzigingen.
- **Verder lezen na een fout** (`gitpaneel.rs`, `lees_verder`): bij een leesfout leest het paneel niet verder. Het tekenen zou er anders meteen opnieuw om vragen. `ververs` probeert het later weer.

## Gevolgen

- De sleutel van de bewaarde lijnen moet alles bevatten waar de lijnen van afhangen.
- Vergelijk na een wijziging een `Lezer` die eerder las met een nieuwe: zie `opnieuw_lezen_ziet_wat_er_veranderde` in `git/tests.rs`.
