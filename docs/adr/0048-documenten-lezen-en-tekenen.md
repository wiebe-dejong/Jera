# Documenten leest grote en kapotte bestanden zonder vast te lopen

## Context

Documenten toont elk bestand dat ik aanklik, ook grote, kapotte en van een ander programma. De lezers en CoreGraphics stellen daar eigen eisen aan.

## Besluit

- **Grenzen** (`documenten.rs`, `MAX_BEWERK`, `MAX_LEES`): boven 2 MB opent een bestand alleen-lezen, want de editor en de opmaak van markdown worden daar traag van. Boven 64 MB leest Jera een bestand niet in. Een pdf wel, want die leest macOS per pagina.
- **Een lezer die struikelt** (`documenten.rs`, `lees`): `lees_bestand` draait in `crash::veilig`, zodat een bestand waarop een lezer omvalt een foutregel geeft.
- **Resolutie van een pdf** (`documenten/pdf.rs`, `PIXELS`): CoreGraphics tekent een pagina 1800 pixels breed, scherp op een Retina-scherm; in beeld is ze hoogstens 900 breed.
- **Een heel lange pagina** (`documenten/pdf.rs`, `MAX_HOOG`): een tekening is hoogstens 16384 pixels hoog, want groter past niet in een texture van de GPU. Een langere pagina wordt smaller getekend. Zo kost een tekening nooit meer dan 118 MB.
- **Onmogelijke maat** (`documenten/pdf.rs`, `maat`): een kapotte pagina kan geen maat hebben of een onmogelijke. Dan staat er een leeg vel van 595 bij 842.
- **Volgorde van de kleuren** (`documenten/pdf.rs`, `BGRA`): het getal is `kCGImageAlphaPremultipliedFirst` met `kCGBitmapByteOrder32Little`. Dat geeft BGRA, zoals GPUI het wil, ook al heet het type `RgbaImage`.
- **Buffer voor CoreGraphics** (`documenten/pdf.rs`, `teken`): de `unsafe` is veilig omdat de buffer precies breedte × hoogte × 4 groot is en langer leeft dan de context. Daarom staat `drop(context)` voor het gebruik van de buffer.
- **Beelden uit de GPU** (`documenten/pdf.rs`, `Pdf::weg`): een beeld dat niet meer nodig is, moet uit het geheugen van de GPU met `drop_image`. Dat gebeurt bij het volgende tekenen, dus tot dan staat het in `weg`.
- **Oude tekening** (`documenten/pdf.rs`, `Pdf::versie`): telt op bij elke nieuwe versie van het bestand, zodat een tekening die nog op de achtergrond liep niet terugkomt.
- **Csv uit Excel** (`documenten/tabel.rs`, `lees_csv`): een Nederlandse Excel schrijft csv met puntkomma's, dus Jera kiest het scheidingsteken naar de eerste regel.
- **Getallen in een werkboek** (`documenten/tabel.rs`, `Gemeten::new`): een werkboek heeft vaak zijn kop in de eerste rij. Die rij telt niet mee bij de vraag of een kolom alleen getallen heeft.
- **Breedte van een teken** (`documenten/tabel.rs`, `TEKEN`): in JetBrains Mono is een teken 600 van de 1000 eenheden breed, dus 0,6 keer de lettergrootte.
- **Links in de editor** (`documenten/bewerk.rs`, `Bewerk::toon`): de editor van GPUI Kit zet zelf 6 px voor elke regel. Die gaat van de marge af, zodat de tekst staat waar hij bij lezen staat.
- **Plek van een tab** (`documenten.rs`, `tab_in_beeld`; `documenten/tabel.rs`, `kies`): tussen de tabs en de bladen staan lijnen als eigen onderdeel. Tab n is daarom onderdeel 2n + 1 en blad n onderdeel 2n. Waar een tab staat is pas na het tekenen bekend, dus het schuiven gebeurt in `defer`.
- **De `test` van GPUI** (`documenten/tabel.rs`, `tests`): de tests noemen elke naam los en niet `super::*`, want daarmee komt de `test` van GPUI mee.

## Gevolgen

- Een andere letter vraagt een andere `TEKEN`.
- Een lijn meer of minder tussen de tabs verandert de rekensom voor het schuiven.
