# Ophalen en updaten overschrijven geen eigen werk

## Context

Het paneel haalt vanzelf op, terwijl ook een sessie in de terminal dat kan doen. Een update verandert bestanden in de map. Git meldt sommige botsingen niet of alleen in woorden.

## Besluit

- **Geen hooks bij ophalen** (`git/acties.rs`, `fetch`): ophalen gaat ook vanzelf, en een hook die bij de repo zat hoort dan niet te draaien. Vandaar `core.hooksPath=/dev/null`.
- **Twee keer ophalen tegelijk** (`git/acties.rs`, `opnieuw_bij_slot`): haalt er tegelijk iets anders op in dezelfde repo, dan laat git één van de twee mislukken met `cannot lock ref`. De ander heeft de ref dan al bijgewerkt, dus één keer opnieuw lukt. Zonder die tweede poging mislukte in de test `update_alles_tegelijk_met_ophalen` ongeveer de helft van de rondes.
- **Niet ophalen tijdens een actie** (`gitpaneel.rs`, `haal_op`): twee keer ophalen tegelijk laat er een mislukken. Een `Soort::Slot` bij het ophalen toont het paneel niet, want dan haalde een sessie net zelf op.
- **Branch in de weg** (`git/acties.rs`, `fetch`; `Soort::Botsing`): `feat` en `feat/x` kunnen in git niet naast elkaar. Staat er een in de weg die op de remote al weg is, dan ruimt Jera die op met `git remote prune` en haalt hij opnieuw op. Een lokale branch gooit Jera niet weg.
- **Nieuwere git, andere melding** (`git/draai.rs`, `soort`): bij het ophalen meldt een nieuwere git een branch in de weg met `some local refs could not be updated`, zonder `cannot lock ref`. Ook dat is `Soort::Botsing`.
- **Nieuwere git, ook `origin/HEAD`** (`git/tests.rs`, `ophalen_ruimt_een_branch_in_de_weg_op`): een nieuwere git zet bij het ophalen ook `origin/HEAD` neer. De test laat die weg uit de lijst met branches, zodat hij met elke git klopt.
- **Rebase of alleen vooruit** (`git/acties.rs`, `update`; `git.rs`, `Branch::bij_te_werken`): staat de branch uitgecheckt, dan gaat de update met een rebase in die map. Anders alleen als het zonder samenvoegen kan, want zijn beide kanten verder, dan is een rebase in zijn map nodig.
- **Conflict tijdens de rebase** (`git/acties.rs`, `werk_bij`): `git rebase --abort` zet alles terug zoals het was, ook wat nog niet gecommit is.
- **Genegeerde bestanden** (`git/acties.rs`, `werk_bij`): git schrijft zonder iets te zeggen over een genegeerd bestand heen, zoals een eigen `.env`. Jera zoekt daarom eerst welke nieuwe bestanden al in de map staan en stopt met `Soort::InDeWeg`. Delen de twee kanten geen commit, dan vergelijkt hij met `HEAD`.
- **Bekende bestanden mogen** (`git/acties.rs`, `werk_bij`): wat git hier al kent gaat goed. Is `core.ignorecase` aan, dan is `Readme.md` ook `README.md`.
- **Autostash die niet past** (`git/acties.rs`, `werk_bij`): de update kan lukken terwijl niet-gecommit werk er niet meer op past. Git zegt dat alleen in woorden. Jera vergelijkt daarom de bovenste stash van voor en na, en meldt `Soort::ConflictBewaard`.
- **Volledige ref bij push** (`git/acties.rs`, `push`): `refs/heads/<branch>` voluit, want een tag kan net zo heten.
- **Push pas zonder achterstand** (`gitpaneel/menu.rs`, `acties`; `gitpaneel/commit.rs`, `commit_vak`): push staat er pas als er niets te halen is, anders weigert GitHub hem. De regel staat op beide plekken.
- **Moment van ophalen** (`git/lezen.rs`, `laatst_opgehaald` en `Lezer::lees`): een mislukte poging laat een lege `FETCH_HEAD` achter. Dan telt het vorige moment.
- **Fout zonder netwerk** (`gitpaneel.rs`, `haal_op`): zonder netwerk mislukt het elke keer hetzelfde. Dezelfde soort fout komt maar één keer in het logboek.

## Gevolgen

- Haal de controle op genegeerde bestanden niet weg omdat `git pull` al controleert: dat doet het hier niet.
- De herhaling bij `cannot lock ref` is nodig zolang een sessie in dezelfde repo kan ophalen.
