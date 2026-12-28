# Een branch gaat alleen weg als er niets verloren gaat

## Context

`verwijder` en `opruimen` halen gemergde branches weg, hier en op GitHub. Tussen het tonen en het klikken kan er een commit bij komen.

## Besluit

- **Wat weg mag** (`gitpaneel/menu.rs`, `gemerged`; `Branch::alles_erin`): alleen een gemergde branch waarvan alles op de basis staat, die nergens uitgecheckt is, waar niets geparkeerd is en waarvan niets alleen hier staat. Kwam er na de merge nog iets bij, dan staat dat niet op de basis en is `alles_erin` onwaar.
- **Hoofdletters** (`git/acties.rs`, `verwijder_een`): op een schijf zonder verschil tussen hoofdletters kan `Feat` het bestand van `feat` zijn. Bestaat er zo'n tweede branch, dan weigert Jera.
- **Eerst op GitHub** (`git/acties.rs`, `verwijder_een`): mislukt dat, dan staat hier alles nog.
- **Al weg op GitHub** (`git/acties.rs`, `verwijder_een`): GitHub kan de branch na de merge zelf hebben weggehaald. Dan verwijdert Jera alleen de lokale `refs/remotes`-ref.
- **Alleen op de commit die ik zag** (`git/acties.rs`, `verwijder_een`): tussen de controle en het verwijderen kan er een commit bij komen. Op GitHub gaat de branch weg met `--force-with-lease=<ref>:<commit>`, hier met `update-ref -d <ref> <commit>`. Staat er intussen iets anders, dan weigert git en blijft de branch staan. `git branch -d` ziet een squash-merge niet als gemerged, en `-D` kijkt niet naar de commit.
- **Wat `branch -D` verder deed** (`git/acties.rs`, `verwijder_een`): Jera ruimt daarna zelf de instellingen onder `branch.<naam>` op.
- **Nog in gebruik** (`git/acties.rs`, `niet_in_gebruik`): `update-ref` haalt ook een branch weg die in een worktree uitgecheckt is of daar een rebase of bisect doet. Een `git fetch` van de branch naar zichzelf verandert niets en weigert precies dan.
- **Terug te halen** (`git/acties.rs`, `verwijder_een`): de naam en de commit staan in het logboek. `git branch <naam> <commit>` haalt hem terug.

## Gevolgen

- Verwijder een branch nooit zonder de commit erbij die bij het tonen gelezen is.
- Git kijkt niet of de branch gemerged is; dat doen alleen de eigen controles vooraf.
- Verander de volgorde (GitHub, dan lokaal) niet.
