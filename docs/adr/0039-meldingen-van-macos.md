# Een melding komt één keer per keer wachten en alleen uit een app-bundel

## Context

Jera meldt via macOS dat een sessie wacht als Jera niet vooraan staat. De status van een sessie kan snel wisselen, en na een start komen veel sessies tegelijk terug. De API voor meldingen stelt zelf ook eisen.

## Besluit

- **Beslissen los van macOS** (`meldingen.rs`, `Volger` en `macos`): `Volger` beslist en weet niets van macOS; `macos` brengt het over. In een melding staan het project, de naam van de sessie en de staat, verder niets uit het gesprek.
- **De tekst** (`meldingen.rs`, `bericht`): het project is de titel, en elke sessie heeft een regel met haar naam en staat. Bij meer projecten staat het project ook in de regel. Een sessie zonder eigen naam heet naar haar project; dat staat er dan één keer.
- **Alleen in een app-bundel** (`meldingen.rs`, `macos::bundel`): buiten een app-bundel stopt macOS het programma. Alles in `macos` behalve `bundel` mag dus alleen na een controle met `bundel`.
- **Verzamelen** (`meldingen.rs`, `VERZAMEL`): een sessie moet 2 seconden wachten voor er een melding komt. Wat er in die tijd bij komt, gaat mee.
- **Rust** (`meldingen.rs`, `RUST`): na een melding blijft het 30 seconden stil over dezelfde sessie. Wacht ze daarna nog, dan komt de melding alsnog.
- **Tellen per keer** (`meldingen.rs`, `Kijk::keer`): elke keer wachten of klaar zijn krijgt een nummer, zodat een melding bij één keer hoort.
- **Sessies die bij de start terugkomen** (`meldingen.rs`, `Zicht::opgestart`): een teruggezette sessie meldt niets tot ze voorbij haar start is. Begint een sessie opnieuw, dan telt ook haar opstarten weer niet als werk.
- **Wat klaar is** (`meldingen.rs`, `Volger::ronde`): klaar is alleen wie net nog werkte of wachtte. Wie dat al was, blijft het. De gekozen sessie wordt idle in plaats van net klaar, dus beide statussen tellen.
- **Niet alsnog** (`meldingen.rs`, `Volger::ronde`): wat er al stond toen de gebruiker keek, of wat hij niet wil weten, komt later niet alsnog.
- **De klik** (`meldingen.rs`, `Volger::sessie`): een klik op een melding met meer sessies gaat naar de dringendste. Dat is de kleinste waarde van `Status`, dus de volgorde van die enum telt.
- **Toestemming vragen** (`meldingen.rs`, `macos::toon`): de start vraagt de gebruiker niets. De eerste echte melding laat macOS om toestemming vragen; daarna antwoordt het meteen.
- **Het wachten kan al voorbij zijn** (`meldingen.rs`, `GEWENST`): toestemming en het tonen komen later terug. Daarom kijkt Jera voor en na het tonen of de melding er nog hoort te staan.
- **Opruimen bij het afsluiten** (`meldingen.rs`, `ruim_op`): een melding zonder Jera brengt de gebruiker nergens, dus Jera haalt ze weg.
- **De luisteraar blijft van Jera** (`meldingen.rs`, `LUISTERAAR`): macOS houdt de delegate zelf niet vast. Zonder deze verwijzing verdwijnt hij.
- **Subklasse van `NSObject`** (`meldingen.rs`, `Luisteraar`): dit is veilig omdat NSObject niets van een subklasse vraagt en deze geen `Drop` heeft. De aanroep in `macos::start` is `new` van NSObject.
- **Verwijzingen in een blok** (`meldingen.rs`, `macos::kijk_toestemming` en `macos::noteer`): macOS geeft een geldig object zolang het blok loopt; een fout kan ook leeg zijn. Bewaar ze dus niet na het blok.

## Gevolgen

- Een nieuwe functie in `macos` mag nooit lopen zonder controle met `bundel`.
- Geef `Luisteraar` geen `Drop` zonder de veiligheid opnieuw te bekijken.
- Een andere volgorde in `Status` verandert waar een klik heen gaat.
