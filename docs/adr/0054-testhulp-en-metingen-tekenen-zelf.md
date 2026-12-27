# De testhulp en de metingen tekenen het venster zelf

## Context

macOS tekent een venster niet als het scherm slaapt of het venster bedekt is, en remt een app op de achtergrond. Een proef moet dan toch kloppen, zonder iemand uit zijn werk te halen.

## Besluit

- **Zelf tekenen** (`testhulp.rs`, `start`; `documenten.rs`, `schermafdruk`): voor elk beeld roept de testhulp zelf `window.draw` aan, want bij een slapend scherm of een bedekt venster doet macOS dat niet.
- **Nooit een halve afbeelding** (`testhulp.rs`, `start`): de afbeelding gaat eerst naar een bestand ernaast en krijgt dan zijn naam, zodat wie hem leest nooit een halve krijgt.
- **Een beeld tussen de stappen** (`testhulp.rs`, `start`): bij `sleep` tekent de testhulp na elke stap, want wat indrukken of bewegen verandert geldt pas dan. Bij `boom` tekent hij twee keer: de eerste keer maakt pas het volgende beeld de boom.
- **Een toets is neer en op** (`testhulp.rs`, `druk`): een knop doet zijn werk pas bij het loslaten van Enter of spatie. Enter gaat als los `KeyDown`, want `dispatch_keystroke` maakt er ook tekst van in het veld en dat doet macOS niet.
- **Toetsen via AppKit** (`testhulp.rs`, `toetscode`): de toets gaat rechtstreeks naar het eigen venster, dus niet naar andere apps. `inputContext` wordt eerst geactiveerd, zodat het ook werkt als een andere app vooraan staat.
- **Veiligheid van de AppKit-aanroepen** (`testhulp.rs`, `toetscode`, `vraag_boom`; `toegankelijk.rs`, `bewaar_boom`): de `unsafe` is veilig omdat alles op de main thread gebeurt, met een venster dat bestaat zolang de testhulp loopt. `__CGEvent` is hoe het type heet in de aanroep van AppKit. Elk `NSView` kent `accessibilityChildren` en `subviews`.
- **De boom van een schermlezer** (`testhulp.rs`, `vraag_boom`): de testhulp vraagt het venster om zijn onderdelen zoals een schermlezer dat doet; pas vanaf dan houdt GPUI de boom bij.
- **Jera blijft op de achtergrond** (`main.rs`, `naar_voren`): met `JERA_SHOT` of `JERA_MEET` komt Jera niet naar voren, want een proef haalt niemand uit zijn werk.
- **Wat de meting meet** (`meet.rs`, `start`, `BEELD`): Jera meet zichzelf in een proefomgeving, print per meting `meet <naam> <getal>` en stopt. Laat macOS niets tekenen, dan tekent de meting zelf zodra er iets verandert, hoogstens 120 keer per seconde. Ze meet dus het werk van Jera; het laatste stuk, van de videokaart naar het scherm, zit er niet in.
- **Zichtbaar venster** (`meet.rs`, `start`, `draai`): is het venster te zien, dan tekent GPUI zelf, op de klok van het scherm. Er is dan bij de stroom alleen een aantal beelden, dus de meting tekent één keer zelf voor de duur.
- **Welke terminal telt** (`meet.rs`, `start`): alleen de terminals van de tab in beeld wekken de meting. GPUI tekent het venster namelijk opnieuw als een terminal verandert die het bij het vorige beeld las.
- **Volgorde van de metingen** (`meet.rs`, `draai`): eerst zes seconden wachten en op git, zodat alle shells op zijn en de eerste keer lezen klaar is. De achtergrond komt als laatste, want daar remt macOS Jera en dat werkt even door.
- **Geen vertraging door macOS** (`meet.rs`, `wakker`): `beginActivityWithOptions` houdt macOS ervan af Jera te vertragen, zoals bij een app waarin iemand werkt.
- **Geheugen** (`meet.rs`, `geheugen`): de meting gebruikt `ri_phys_footprint`, in MB, omdat Activiteitenweergave het geheugen zo telt.
- **Veiligheid van de meetaanroepen** (`meet.rs`, `verbruik`, `rekentijd`, `wakker`): `proc_pid_rusage` vult een struct van precies deze soort (`rusage_info_v4`) en `getrusage` een struct van alleen getallen, dus nullen vooraf zijn geldig. `NSProcessInfo` kent beide aanroepen in `wakker`, en `aan` komt uit de eerste.

## Gevolgen

- Haal het zelf tekenen niet weg omdat het op een open scherm overbodig lijkt.
- Getallen van een zichtbaar en een bedekt venster zijn niet hetzelfde gemeten; `meet zichtbaar` zegt welke het was.
