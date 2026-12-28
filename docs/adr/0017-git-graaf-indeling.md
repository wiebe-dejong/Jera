# De indeling van de graaf volgt vaste regels

## Context

De graaf toont per branch één lijn, op tijd. `SPEC.md` en `stijl/design-system/components/GitPaneel` beschrijven hoe hij eruitziet. Hier staan de redenen achter regels die in de code vreemd lijken.

## Besluit

- **Welke lijn doorloopt** (`gitpaneel/indeling.rs`, `doorlopend`): een vaste branch, een branch zonder basis en een branch met commits van voor zijn aftakpunt lopen door tot onderaan. Dat geldt ook voor een branch die aftakte voordat zijn basis dat deed, want daar bestond de lijn van de basis nog niet. Al het andere is een zijtakje, ook als er een branch aan hangt.
- **Marge van twee** (`gitpaneel/indeling.rs`, `kies`): tot en met zestien branches staan ze er allemaal, bij een maximum van veertien. Eén of twee achter een knop scheelt niets.
- **Lengte van een dag** (`gitpaneel/indeling.rs`, `Dagen::zet`): een dag duurt hooguit 25 uur, vandaar de grens van 90.000 seconden.
- **Strepen inkorten** (`gitpaneel/tekening.rs`, `snij_strepen`): een gestreepte lijn wordt ingekort tot wat in beeld is, met hele strepen. Zo schuiven de strepen mee met de graaf.
- **Breedte van een teken** (`gitpaneel.rs`, `TEKEN`): een teken in JetBrains Mono is 0,6 px breed per px lettergrootte. De plek en breedte van namen en knoppen rekenen hiermee.
- **Smalste paneel** (`gitpaneel.rs`, `SMALST`): 230 px, want smaller passen de knoppen van de commit view niet meer.
- **Klikken naast een punt** (`gitpaneel.rs`, `doel_op`): een klik pakt het dichtstbijzijnde punt binnen 30 px opzij en 20 px boven of onder. Punten op een lijn liggen dichter bij elkaar, dus langs een lijn zit geen gat. Een knop telt alleen als de muis erin staat.
- **Klik op geparkeerd werk** (`gitpaneel/tekening.rs`, `teken_branch`): staat er alleen geparkeerd werk, dan opent het bolletje het menu en niet de commit view, want er is eerst een checkout nodig.
- **Eén richting scrollen** (`gitpaneel.rs`, `graaf`): alleen de grootste richting telt, anders schuift de graaf opzij terwijl ik naar beneden scrol.

## Gevolgen

- Een ander lettertype vraagt een andere `TEKEN`.
- De tests in `gitpaneel/tests.rs` leggen de zijtakjes en doorlopende lijnen vast.
