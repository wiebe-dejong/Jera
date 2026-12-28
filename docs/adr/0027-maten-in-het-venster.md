# Kleine afspraken over maten en plek in het venster

## Context

Een paar onderdelen in de titelbalk, de sessielijst en de lade zijn anders opgebouwd dan je zou verwachten. Dat lijkt op te ruimen, maar het breekt dan het scrollen, het klikken of de tekst.

## Besluit

- **Een tab en zijn lijn zijn één onderdeel** (`venster/titelbalk.rs`, `project_tab`): zo kan `rol_naar_tab` op de plek van de tab rekenen.
- **Aantal en kruisje staan er allebei altijd** (`venster/titelbalk.rs`, `aantal_of_kruis`): onder de muis staat het kruisje op de plek van het aantal. Beide blijven bestaan en wisselen alleen in zichtbaarheid, zodat het kruisje er nog is als de muis tijdens de klik iets beweegt.
- **Breedte van een letter** (`venster/titelbalk.rs`, `project_tab`): in deze letter is elk teken 0,6 keer zo breed als hoog. Daarmee rekent Jera uit of een projectnaam wordt afgekapt en een kaartje nodig heeft.
- **De sessielijst is een kolom** (`venster/sessielijst.rs`, `sessielijst`): zonder `flex_col` valt de marge boven de eerste map weg en scrolt de laatste regel niet in beeld.
- **Een lange naam achter een commando** (`venster/poortenpaneel.rs`, `poort_rij`): een korte naam past altijd. Een lange, meer dan 15 tekens, krijgt wat er over is, en minstens `B_WIE`.
- **Een submenu staat naast zijn regel** (`venster/bestandsboom.rs`, `sub_boven`): het submenu ligt naast het hele menu, dus Jera telt op wat er boven de regel staat. "in app openen" staat er alleen bij wat Documenten toont maar niet bewerkt; `in_app` bepaalt zowel de regel als de marge.

## Gevolgen

- Een andere letter in `thema.rs` vraagt een andere factor dan 0,6.
- Zet geen los onderdeel tussen de tabs: dan schuift de verkeerde tab in beeld.
- Komt er een regel bij boven "nieuw" of "pad kopiëren", dan moet die in `sub_boven` mee.
