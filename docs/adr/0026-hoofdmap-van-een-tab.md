# Jera zoekt de hoofdmap van een repo zelf, zonder git te starten

## Context

Een tab hoort bij de hoofdmap van een repo. Jera zoekt die bij het starten van een sessie op de main thread, dus het mag niet lang duren.

## Besluit

- **Alleen bestanden** (`venster.rs`, `repo_root`): de hoofdmap is waar `.git` staat. Een worktree valt onder zijn repo, en een map zonder git is zijn eigen hoofdmap. De functie kijkt alleen in bestanden, daarom mag ze op de main thread. Tijdens het tekenen niet: een sessie onthoudt haar hoofdmap in `Sessie::root`.
- **`.git` als bestand** (`venster.rs`, `repo_root`): een worktree of submodule heeft een bestand dat met `gitdir:` naar de echte map wijst. Zonder `commondir` in die map is het een submodule, en die is haar eigen repo.
- **De thuismap** (`venster.rs`, `OpenenEvent::Gekozen`): elke map ligt onder de thuismap. Daarom telt de tab van de thuismap alleen als ik de thuismap zelf kies.

## Gevolgen

- Start in `repo_root` geen git.
- Wie een map bij een tab zoekt met `starts_with`, moet de thuismap apart houden.
