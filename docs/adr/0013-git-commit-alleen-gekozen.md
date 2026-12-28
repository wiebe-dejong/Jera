# Een commit neemt precies de gekozen bestanden mee

## Context

In de commit view kies ik bestanden met een vinkje. Git heeft daarnaast een index, met wat al klaargezet is, en bijzondere gevallen waarin een commit met paden iets anders doet dan je verwacht.

## Besluit

- **De rest blijft gelijk** (`git/acties.rs`, `commit`): wat niet gekozen is blijft zoals het was, ook als de commit mislukt.
- **Zelfde branch** (`git/acties.rs`, `op_branch`): commit en update kijken eerst of de map nog op de branch van het paneel staat, want een sessie kan intussen gewisseld zijn.
- **Soms de hele index** (`git/acties.rs`, `commit`, `heel`): een merge gaat als geheel, en bij een naam waarvan alleen de hoofdletters veranderen kan git geen deel committen. Dan commit Jera zonder paden, en weigert hij met `Soort::Deel` als er iets klaarstaat dat niet gekozen is.
- **Uit git gehaald maar nog op schijf** (`git/acties.rs`, `commit`, `uit_git`; `Wijziging::uit_index`): na `git rm --cached` staat het bestand nog op schijf. Een commit met paden zou het er weer in zetten, en een geheim zoals `.env` mag niet alsnog mee. Ook dan gaat de hele index.
- **Wat `git add` niet kent** (`git/acties.rs`, `commit`): wat al uit de index is kent `git add` niet meer. De oude naam van een hernoemd bestand gaat alleen mee als die hernoeming nog niet klaarstaat.
- **Geen `git add` zonder paden** (`git/acties.rs`, `commit`): `git add -A` zonder paden zou alles klaarzetten.
- **Nieuwe bestanden** (`git/acties.rs`, `commit`): `git commit` met paden leest de inhoud zelf uit de map. Een nieuw bestand moet git alleen eerst kennen, met `git add -N`.
- **Index na een hook** (`git/acties.rs`, `index_als_commit`): bij een commit met paden krijgt een hook een tijdelijke index. Wat hij daarin aanpast of toevoegt zou in de echte index blijven staan zoals het was. Jera zet daarom de paden uit de laatste commit gelijk aan die commit. Mislukt dat, dan komt het alleen in het logboek, want de commit zelf is gelukt.
- **Letterlijke paden** (`git/draai.rs`, `doe_een_keer`): `app/[id]/page.tsx` is een pad en geen patroon. Jera zet `:(literal)` voor elk pad en gebruikt `--literal-pathspecs` niet, want dat geldt ook in een hook. Een hook zoals lint-staged kijkt zelf met een patroon.
- **Paden via de invoer** (`git/draai.rs`, `doe_met`): zo is de lijst nooit te lang voor een commando en is elk teken in een naam goed.
- **Bericht letterlijk** (`git/acties.rs`, `commit`): het bericht mag op een optie (`--amend`) of op commentaar (`#12 rest`) lijken. Het gaat als waarde van `-m` mee, met `--cleanup=whitespace`.
- **Conflict zonder tekens** (`git/acties.rs`, `open_conflict`): in een binair bestand, en als één kant het bestand verwijderde, zet git geen `<<<<<<<`. Het laat één kant staan. Is de inhoud nog gelijk aan een van de kanten, dan telt het conflict als open.
- **Submodules** (`git/lezen.rs`, `wijzigingen`): van een submodule telt alleen een andere commit. Wat erin gewijzigd is kan deze repo niet committen.
- **Hernoemd en gekopieerd** (`git/lezen.rs`, `wijzigingen`): bij `git status -z` volgt na `R` en `C` nog de oude naam. Bij een kopie blijft het oude bestand zoals het is, dus alleen `R` krijgt `oud`.
- **Klaargezet en daarna weg** (`git/lezen.rs`, `wijzigingen`): de status `AD` telt niet, want er is niets te committen.
- **Repo in de repo** (`git/lezen.rs`, `wijzigingen`): een onbekende map die op `/` eindigt is een andere repo, zoals een worktree van Claude. Daar blijft git van af en telt hij niet mee.
- **Twee keer genoemd** (`git/lezen.rs`, `wijzigingen`): een bestand dat uit de index is en nog op schijf staat noemt git als verwijderd en als nieuw. De verwijdering gaat voor.

## Gevolgen

- Vervang de paden niet door gewone argumenten of door `--literal-pathspecs`.
- Vereenvoudig `heel` niet zonder de tests voor `git rm --cached`, hoofdletters en merges in `git/tests.rs`.
