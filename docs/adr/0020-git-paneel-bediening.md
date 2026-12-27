# Het git-paneel houdt rekening met Claude, focus en vreemde invoer

## Context

Het paneel staat naast een terminal waarin Claude in dezelfde map kan werken. Verder stelt GPUI eisen aan tekenen en focus, en komen namen en meldingen van buiten.

## Besluit

- **Geen checkout als Claude bezig is** (`gitpaneel.rs`, `kan` en `doe`): een checkout verandert de bestanden onder Claude. `doe` controleert dit nog eens, omdat de actie ook via `Opnieuw` kan komen.
- **Klik van een schermlezer** (`gitpaneel.rs`, `over_graaf`): de vakken over de tekening hebben geen eigen klik. Een klik van de schermlezer komt als muisklik bij de graaf.
- **Volgorde van de focus** (`gitpaneel/commit.rs`, `open_commit`): eerst het menu dicht, dan pas onthouden wat de focus heeft. Zo krijgt wat voor het menu de focus had hem na de commit terug.
- **Focus in het menu** (`gitpaneel/menu.rs`, `open_menu`): de eerste regel krijgt de focus pas na dit beeld, want daarvoor staan de regels er nog niet.
- **⌘J vanuit het menu** (`gitpaneel/menu.rs`, `menu_vak`): ⌘J gaat naar de terminal. Het menu sluit eerst en geeft de actie door, anders zou het blijven staan.
- **Lange namen** (`gitpaneel/menu.rs`, `menu_vak`): een naam zonder spaties breekt niet vanzelf af, dus Jera knipt hem in stukken van 36 tekens.
- **Nieuwe regel in een bestandsnaam** (`gitpaneel/commit.rs`, `bestand_regels`): die zou de rij oprekken en wordt als `⏎` getoond.
- **Veel bestanden** (`gitpaneel/commit.rs`, `commit_vak`): de lijst tekent alleen de regels die in beeld zijn, want een nieuw project kan duizenden bestanden hebben.
- **Lange meldingen** (`gitpaneel/staten.rs`, `fout_vak`): een regel uit een hook kan heel lang zijn. Het paneel toont hooguit 200 regels van 500 tekens.
- **Geen repo van de thuismap** (`gitpaneel/staten.rs`, `leeg_vak`): in de thuismap staat de knop `Maak repo` er niet, want van de hele thuismap maakt niemand een repo.
- **Testhulp `teken`** (`gitpaneel/commit.rs`, `test_paneel`): deze stap verandert het venster een punt van maat, want een venster dat achter een ander ligt tekent anders niet.
- **Import in de tests** (`gitpaneel/tests.rs`): geen `super::*`, want dan komt `test` uit gpui mee.

## Gevolgen

- Een nieuwe actie die bestanden in de map verandert hoort in `kan` te worden afgewogen.
- Een nieuwe knop in het menu moet ook met het toetsenbord en na het sluiten van het menu goed omgaan met de focus.
