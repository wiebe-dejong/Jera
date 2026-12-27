# Jera leest een vreemde repo pas als hij geen programma's kan starten

## Context

Wie een map met `.git` krijgt, bijvoorbeeld als zip, krijgt ook de config van een ander. Daarin kan een programma staan dat al bij `git status` of `git fetch` start. Het paneel leest en haalt vanzelf op.

## Besluit

- **Eerst kijken** (`git/vertrouw.rs`, `mag_lezen`): lezen mag vanzelf als de config van de repo zelf geen programma's laat starten, of als ik in Claude Code al zei dat ik de map vertrouw.
- **Welke instellingen tellen** (`git/vertrouw.rs`, `programmas`): instellingen uit het bereik `local` en `worktree` die bij lezen of ophalen een programma starten. `core.fsmonitor` en hooks horen er niet bij: `commando` in `git/draai.rs` zet `core.fsmonitor` uit, en `vraag` in `git/draai.rs` en `fetch` in `git/acties.rs` zetten de hooks uit. Een hook die in de config zelf staat (`hook.<naam>.command`, sinds een nieuwere git) trekt zich daar niets van aan en telt dus wel mee.
- **Ook ingesloten config** (`git/vertrouw.rs`, test `config_van_een_ander_start_niets`): een repo openen mag niets van een ander starten, ook niet via een ander configbestand met `include.path`.
- **Vertrouwen van Claude Code** (`git/vertrouw.rs`, `claude_config`): Claude Code bewaart welke mappen ik vertrouw in `.claude.json`, naast `~/.claude`, of in de verlegde map van `CLAUDE_CONFIG_DIR`.
- **Elke worktree apart** (`git/vertrouw.rs`, `mag_worktree`; `git/lezen.rs`, `lees_worktrees`): de lijst met worktrees komt uit de repo zelf en kan elke map noemen. Voor er iets in een andere worktree draait, moet die bij dezelfde repo horen: dezelfde gegevens als de tab, met een eigen gegevensmap die daar of in `worktrees` daaronder staat. Daarna geldt voor de config van de worktree hetzelfde als voor die van de tab, want een worktree kan eigen config hebben. Vertrouw ik de tab, dan ook de worktrees van dezelfde repo.
- **Anders bestaat hij niet** (`git/lezen.rs`, `lees_worktrees`): een worktree die niet mag, valt helemaal weg. Zijn branch heeft dan geen map, dus ook commit, update en terugzetten draaien er niet.
- **Het echte pad** (`git/vertrouw.rs`, `mag_worktree`): het pad uit de lijst kan `..` of een symlink bevatten en zo langs een vertrouwde map lopen. Jera kijkt daarom naar het echte pad.
- **De hoofdmap van de tab** (`git/lezen.rs`, `Lezer::lees`): `core.worktree` kan naar een andere repo wijzen. Heeft de hoofdmap andere gegevens dan de tab, dan leest Jera niets en geeft hij een fout.
- **Niet in submodules kijken** (`git/lezen.rs`, `wijzigingen`; `git/acties.rs`, `werk_bij`; `git/bericht.rs`, `vraag`): met `--ignore-submodules=dirty` start git geen `git status` in een submodule, die eigen config heeft.
- **Lezen draait geen hooks** (`git/draai.rs`, `vraag`): ook lezen kan ophalen. In een halve kloon haalt git de ontbrekende bestanden vanzelf, en daarna kan hij opruimen en een hook starten. Alleen de vraag waar de hooks staan (`--git-path`) krijgt de echte map. Een actie van mij gaat door `doe` en draait haar hooks gewoon.
- **Een halve kloon mag ophalen** (`git/draai.rs`, `vraag`): zonder ophalen mislukt `git status` daar soms, en `GIT_NO_LAZY_FETCH` bestaat alleen in een nieuwere git. Wat bij dat ophalen een programma start staat in `programmas`. Een remote met `ext::` weigert git zelf, tenzij `protocol` in de config staat, en die telt mee.
- **Ook voor het ophalen kijken** (`git/acties.rs`, `haal_op`): de config kan veranderen nadat de repo goed gelezen is. Mag het niet, dan meldt het lezen dat al, dus `haal_op` in `gitpaneel.rs` toont het niet nog eens.
- **De diff van een submodule** (`git/bericht.rs`, `vraag`): met `diff.submodule=diff` start git een eigen diff in de submodule, met de config daarvan. `--submodule=short` noemt alleen de commits.
- **Los van mijn Claude Code in tests** (`git/vertrouw.rs`, `claude_config`): in een test is er geen config van Claude Code, anders hangt de uitkomst af van wat ik op deze Mac vertrouw.

## Gevolgen

- Komt er een git-commando bij dat vanzelf draait, controleer dan welke config daarbij een programma start en vul `programmas` aan.
- Laat git bij een diff nooit zelf de vorm van een submodule kiezen.
- Zet `core.fsmonitor=false` en `core.hooksPath=/dev/null` niet weg: de lijst rekent erop.
- Draait er git in een map die uit de repo zelf komt, laat die dan eerst door `mag_worktree` gaan.
- Per worktree kost lezen twee korte git-commando's extra, tegelijk met die van de andere worktrees.
