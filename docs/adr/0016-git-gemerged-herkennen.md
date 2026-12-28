# Jera herkent een gemergde branch uit de commits, zonder gh

## Context

Het paneel laat zien welke branch in welke andere opging. Dat moet werken zonder `gh`, ook na een squash-merge, een rebase of een cherry-pick. Dan is er geen merge-commit die het zegt.

## Besluit

- **Branch van een PR** (`git/graaf.rs`, `Knoop::pr_van`): de naam komt uit de merge-commit, `Merge pull request #12 from eigenaar/branch`. Daar is `gh` niet voor nodig.
- **Squash-merge** (`git/graaf.rs`, `Knoop::pr`; `git/lezen/lijnen.rs`, `squash_kandidaten`): een titel die eindigt op `(#12)` is misschien een squash-merge. Hij telt pas als die commit op de basis precies de wijziging van de branch heeft.
- **Kopie van een commit** (`git/graaf.rs`, `Knoop::schrijver`): de schrijver en het moment van schrijven blijven gelijk bij een cherry-pick en een rebase. Alleen commits die daarin gelijk zijn vergelijkt Jera.
- **Eerst de bestanden** (`git/lezen/lijnen.rs`, `herken_kopieen`; `git/lezen.rs`, `vul`): eerst vergelijken welke bestanden veranderden, want dat is snel. Alleen waar die gelijk zijn volgt het hele verschil.
- **Leeg verschil telt niet** (`git/lezen.rs`, `vul`): zonder verschil valt er niets te vergelijken, dus zo'n paar komt niet in de lijst.
- **Regelnummers weg** (`git/lezen.rs`, `vul`): van een `@@`-regel blijft alleen `@@`, want de regelnummers schuiven als de basis verandert.
- **Binaire bestanden** (`git/lezen.rs`, `vul`): daarvan telt wat het werd, uit de `index`-regel. Dezelfde naam met een andere inhoud is geen kopie.
- **Aftakpunt na een merge** (`git/lezen/lijnen.rs`, `werk`): is een branch gemerged, dan is de merge-base het eindpunt zelf. Het echte aftakpunt ligt onder de merge, dus Jera rekent vanaf de eerste ouder van de merge.
- **Aftakpunt na opnemen van de basis** (`git/lezen/lijnen.rs`, `werk`): nam de branch zijn basis tussendoor in zich op, dan ligt de merge-base hoger, op de laatste commit die zo meekwam. Het aftakpunt is daarom de ouder van de oudste eigen commit.

## Gevolgen

- `verwijder` en `opruimen` vertrouwen op dit resultaat. Een ruimere herkenning kan dus werk laten verwijderen.
- Vervang het aftakpunt niet door een gewone `git merge-base`.
