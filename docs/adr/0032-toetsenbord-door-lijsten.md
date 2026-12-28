# Tab gaat van lijst naar lijst, de pijlen gaan erdoorheen

## Context

Alles in het venster moet met het toetsenbord te doen zijn, maar in de terminal zijn Tab en de pijlen van het programma dat er draait. De lijsten worden bij elk beeld opnieuw getekend, en niet elke rij komt altijd in beeld.

## Besluit

- **⌘J uit de terminal** (`venster/toetsenbord.rs`, `wissel_terminal`): ⌘J gaat uit de terminal naar de linkerkolom en terug, want in de terminal zijn Tab en de pijlen van het programma. Daarbuiten gaat Tab van onderdeel naar onderdeel, gaan de pijlen door een lijst en brengt Escape me terug in de terminal. Een klik met de muis haalt de focus nooit uit de terminal.
- **Eén halte per lijst** (`venster/toetsenbord.rs`, `Lijst`, `Rijen::halte`): voor Tab is elke lijst één halte: de rij met de focus, anders de gekozen rij, anders de eerste. De knoppen in een rij zijn alleen een halte als hun rij dat is.
- **Eerst `begin`, dan de rijen** (`venster/toetsenbord.rs`, `Toetsen::begin`): `begin` moet voor het tekenen van de rijen komen. Het maakt de lijst leeg en onthoudt welke rij de focus had; `gekozen` is de rij waar Tab uitkomt zolang de focus ergens anders is.
- **Rijen buiten beeld tellen mee** (`venster/toetsenbord.rs`, `Toetsen::erbij`): een rij komt ook in de lijst als ze buiten beeld valt en niet getekend wordt, zoals in het blok oud. Daarom is `erbij` los van `maak`.
- **De halte is altijd een getekende rij** (`venster/toetsenbord.rs`, `zet_halte`): Bestanden tekent alleen de rijen die te zien zijn, en Tab komt niet bij een rij die er niet is. Valt de halte buiten beeld, dan is de eerste rij in beeld het.
- **De volgorde van maken is de volgorde van de pijlen** (`venster/sessielijst.rs`, `sessie_menu_vak`): elke aanroep van `Toetsen::regel` zet een regel achteraan. De regels van een menu worden dus gemaakt in de volgorde waarin ze er staan.
- **Enter en spatie** (`venster/toetsenbord.rs`, `lijst_toets`): die zijn op een rij met de focus een klik en komen bij `on_click` uit; `lijst_toets` hoeft er niets voor te doen.
- **Het menu van een rij** (`venster/toetsenbord.rs`, `lijst_toets`): ⌃Enter en ⇧F10 openen het, zoals macOS het menu van een twee-vingerklik met het toetsenbord opent.
- **Een rij met de focus mag uit beeld scrollen** (`venster/toetsenbord.rs`, `Toetsen::buiten_beeld`): Bestanden tekent haar dan niet meer, en zonder rij gaat de focus naar de terminal en typ ik in Claude. Een leeg vak voor de lijst houdt daarom de focus van de halte vast, en Enter doet daar hetzelfde als op de rij. Het vak staat voor de lijst, zodat een getekende rij het wint.
- **Een naamveld blijft in beeld** (`venster/bestandsboom.rs`, `boom`): zou het veld uit beeld scrollen, dan verliest het de focus en krijgt het bestand de halve naam. Bij elk beeld schuift de lijst daarom terug naar de rij die ik hernoem, net als naar die van een nieuw bestand.

## Gevolgen

- Een nieuwe lijst roept `begin` aan voor haar rijen, en `erbij` voor elke rij, ook voor een rij die niet getekend wordt.
- Een regel in een menu verplaatsen betekent ook het maken ervan verplaatsen, anders springen de pijlen.
