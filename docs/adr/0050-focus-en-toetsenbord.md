# De focus blijft waar ik bezig was

## Context

Jera is met het toetsenbord en een schermlezer te bedienen, terwijl de sessie of de editor de toetsen houdt. GPUI kent een onderdeel pas na het tekenen en geeft de focus niet zelf terug, dus Jera regelt dat.

## Besluit

- **Een klik pakt de focus niet** (`toegankelijk.rs`, `Bedien::bereikbaar`): `prevent_default` bij het indrukken laat de focus waar hij is, zodat ik na een klik verder typ in de sessie of de editor.
- **De ring** (`toegankelijk.rs`, `ring`; `dialoog.rs`, `hoofd`): de rand van de focus is `STREEP` dik in `ink` en staat binnen het vlak, zodat er niets verschuift. Bij de hoofdknop staat hij los eromheen, want binnen het vlak valt `ink` weg op `ink`.
- **De ring in Documenten** (`documenten.rs`, `render`): ligt als eigen vlak over de inhoud heen, want een tabel en een pdf hebben een eigen vlak.
- **Een rij met tabs** (`toegankelijk.rs`, `Bedien::tab`): alleen de actieve tab is met Tab te bereiken, daarna gaan de pijlen links en rechts naar de andere. De `focus` is van de rij en hoort bij de actieve.
- **Tab uit een tekstveld** (`toegankelijk.rs`, `TAB_ERUIT`, `tab_eruit`): in een vak met deze context gaat Tab naar het volgende onderdeel; anders springt hij in het veld in. Bij zo'n vak hoort ook `tab_eruit`.
- **Uit de editor** (`documenten.rs`, `toets`): in de editor springt Tab in, dus Escape gaat naar de tab. Vandaar komt Tab bij de knoppen. Op een tab of knop doen spatie en Enter een klik, dus die schuiven daar de inhoud niet.
- **Tekens in een lijst** (`toegankelijk.rs`, `tekenknop`): zijn zelf niet met Tab te bereiken, want in een lijst gaan de pijlen ernaartoe. Buiten een lijst hoort er `bereikbaar` bij, zoals `kruis` doet.
- **Openen** (`openen.rs`, `regel`, `vak`): de focus blijft in het zoekveld en de regels hebben een rol en naam, zodat een schermlezer ze vindt. Een pijl vanaf een knop zet de focus terug in het veld, zodat Enter de gekozen regel opent.
- **De dialoog pakt de focus** (`dialoog.rs`, `Dialoog::render`): de staat bestaat zolang de dialoog in beeld is, dus elke nieuwe dialoog pakt de focus opnieuw. De knoppen zijn pas na het tekenen te vinden, daarom gebeurt dat in `defer`.
- **Begin bij de veilige knop** (`dialoog.rs`, `Begin::Eerste`): de eerste knop is de veilige, en krijgt standaard de focus.
- **De focus teruggeven** (`dialoog.rs`, `on_release`, `geef_focus`): gaat de dialoog dicht, dan krijgt wat eerst de focus had hem terug, tenzij iets anders hem al pakte. Wie de focus wil geven terwijl er een dialoog openstaat, gebruikt `geef_focus`; dan gebeurt het pas als die dichtgaat.
- **Een dialoog die net dicht is** (`dialoog.rs`, `open`): is daar nog even te vinden. `venster/toetsenbord.rs` gebruikt dat om de focus terug te zetten.
- **Eerst de tab, dan de vraag** (`documenten.rs`, `sluit`, `kies`): Jera kiest eerst de tab en toont dan de dialoog, want die geeft de focus straks terug aan wat hem dan heeft. Bij een andere tab gaat de focus altijd mee, want wat hem in de vorige tab had is uit beeld.

## Gevolgen

- Roep `window.focus` niet rechtstreeks aan waar een dialoog open kan staan.
- Zet in een dialoog de veilige knop vooraan, of kies zelf een `Begin`.
