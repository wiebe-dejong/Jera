# Een branch gaat alleen weg als er niets verloren gaat

## Context

`verwijder` en `opruimen` halen gemergde branches weg, hier en op GitHub. Tussen het tonen en het klikken kan er een commit bij komen.

## Besluit

- **Wat weg mag** (`gitpaneel/menu.rs`, `gemerged`; `Branch::alles_erin`): alleen een gemergde branch waarvan alles op de basis staat, die nergens uitgecheckt is, waar niets geparkeerd is en waarvan niets alleen hier staat. Kwam er na de merge nog iets bij, dan staat dat niet op de basis en is `alles_erin` onwaar.
- **Hoofdletters** (`git/acties.rs`, `verwijder_een`): op een schijf zonder verschil tussen hoofdletters kan `Feat` het bestand van `feat` zijn. Bestaat er zo'n tweede branch, dan weigert Jera.
- **Eerst op GitHub** (`git/acties.rs`, `verwijder_een`): mislukt dat, dan staat hier alles nog.
- **Al weg op GitHub** (`git/acties.rs`, `verwijder_een`): GitHub kan de branch na de merge zelf hebben weggehaald. Dan verwijdert Jera alleen de lokale `refs/remotes`-ref.
- **`-D` is nodig** (`git/acties.rs`, `verwijder_een`): git ziet een squash-merge niet als gemerged, dus `git branch -d` zou weigeren.
- **Terug te halen** (`git/acties.rs`, `verwijder_een`): de naam en de commit staan in het logboek. `git branch <naam> <commit>` haalt hem terug.

## Gevolgen

- Omdat `-D` niets controleert, zijn de eigen controles vooraf de enige beveiliging.
- Verander de volgorde (GitHub, dan lokaal) niet.
