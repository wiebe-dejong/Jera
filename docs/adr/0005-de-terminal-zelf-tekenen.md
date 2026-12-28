# De terminal zelf tekenen, per cel en op hele pixels

## Context

`alacritty_terminal` houdt bij wat er in beeld staat; Jera tekent het zelf in GPUI. Een regel is hoger dan de letter, letters uit een ander lettertype hebben een andere breedte, en het programma schrijft door terwijl Jera tekent.

## Besluit

- **Wat de kern niet leest** (`terminal/shell.rs`): `alacritty_terminal` verwerkt alleen OSC 0, 2, 4, 8, 10 tot 12, 50, 52, 104 en 110 tot 112. Andere codes, zoals 7, 9, 133 en 7501, negeert hij; die zijn alleen uit de ruwe uitvoer te lezen.
- **Eerst lezen, dan tekenen** (`terminal/tekenen.rs`, `lees` en `teken`): `lees` haalt onder het slot op wat er te tekenen is, `teken` werkt zonder slot. Zo kan het programma intussen door.
- **Lijnen, blokken, braille en Powerline** (`terminal/tekens.rs`): die tekent Jera zelf. Uit de letter zou er een naad blijven tussen twee regels, want een regel is hoger dan de letter.
- **Hele pixels** (`terminal/tekenen.rs`, `Raster`): alle randen liggen op hele pixels van het scherm. Twee cellen naast elkaar delen hun rand, dus hun vlakken sluiten aan.
- **De tabel van lijntekens** (`terminal/tekens.rs`, `ARMEN`): vier cijfers per teken van U+2500 tot U+257F: links, rechts, boven, onder. 0 is geen, 1 dun, 2 dik, 3 dubbel. Streepjes, afgeronde hoeken en schuine lijnen staan op 0000 en komen uit `lijnteken`.
- **Schuine lijnen** (`terminal/tekenen.rs`, `teken_eigen`): die steken met hun hoeken buiten de cel, dus de cel snijdt ze af.
- **Eén teken per cel** (`terminal/tekenen.rs`, `teken`): elk teken krijgt precies één cel, ook als het uit een ander lettertype komt.
- **Emoji** (`terminal/tekenen.rs`, `teken` en `lees`): een emoji is breder dan zijn cellen en wordt kleiner getekend tot hij past. Een huidskleur, of wat na een verbinder komt, hoort bij de emoji ervoor en wordt er één beeld mee.
- **Strepen in twee lijsten** (`terminal/tekenen.rs`, `lees`): lijnen onder en door de tekst kunnen op één rij door elkaar lopen. Per soort zijn ze wel op volgorde, en dat heeft `voeg_toe` nodig om ze aan elkaar te plakken.
- **Wachten met een nieuwe maat** (`terminal.rs`, `RUST_NA_SLEPEN` en `paint`): een nieuwe maat gaat pas naar het programma als die 150 ms gelijk blijft. Claude Code tekent bij elke nieuwe maat alles opnieuw; tijdens slepen zou dat tientallen keren gebeuren, en de tussenversies blijven dan in beeld staan. Tijdens het wachten kan het oude raster breder zijn dan het vlak, dus wat erbuiten valt wordt afgesneden.
- **Omlopen bij een andere breedte** (`terminal/omloop.rs`): Claude Code breekt zijn tekst zelf af en tekent bij een nieuwe maat alleen zoveel regels opnieuw als het venster hoog is. De geschiedenis erboven bleef zo op de oude breedte staan, met dubbele en afgebroken stukken. Daarom meldt Jera een Claude-sessie na het wachten eerst een venster van 2000 regels hoog (`HOOG`), en pas als Claude daarin klaar is de echte hoogte. Intussen blijft het vorige beeld staan, ongeveer 80 ms.
  - Gemeten met Claude Code 2.1.358: 2000 regels tekent hij, bij 2500 en meer valt hij terug op de oude hoogte. Verder terug dan ongeveer 1700 regels stuurt hij zelf tekst op de oude breedte.
  - Wat Claude niet opnieuw stuurt blijft staan. `voeg_samen` zoekt de eerste letters van de nieuwe tekst op in de oude en plakt ze daar aan elkaar; op letters, want regeleinden en lijnen verschillen per breedte. Zo vindt hij ook de plek terug waar ik naartoe gescrold was.
  - Antwoordt Claude niet binnen een seconde, dan past Jera de oude tekst aan.
  - Bij alleen een andere hoogte is er niets af te breken. `andere_hoogte` houdt dan de regels onder de cursor vast; `Term::resize` gooit die weg.
  - Een gewone terminal en een programma in het alt screen lopen hier niet langs: daar doet de kern of het programma het goed.
- **Alles kiezen** (`terminal.rs`, `TerminalView::alles`): tekent het programma een regel opnieuw, dan wist de kern de selectie. Zolang `alles` aan staat, zet Jera haar bij elk tekenen terug.
- **Slepen buiten de terminal** (`terminal.rs`, `render` van `TerminalView`): tijdens slepen luistert de terminal naar het hele venster, want de div hoort de muis alleen zolang die erboven staat.
- **Loslaten op twee plekken** (`terminal.rs`, `render` van `TerminalView`): de div heeft ook een eigen `on_mouse_up`. Een tik op het trackpad laat los voor het volgende beeld, en dan luistert het venster nog niet.
- **Schermlezer** (`terminal.rs`, `render` van `TerminalView`): de tekst in beeld gaat alleen mee als er een schermlezer meekijkt. Elk beeld opnieuw lezen kost tijd.
- **Het zoekveld** (`terminal.rs`, `zoekveld`): dat ligt over de terminal, zodat het programma zijn maat houdt.
- **Hoofdletters bij zoeken** (`terminal.rs`, `zoek_in`): die tellen alleen als ik ze typ. Dat doet `RegexSearch` van `alacritty_terminal` zelf.

## Gevolgen

- Houd het slot van de terminal niet vast tijdens het tekenen.
- Reken in `tekens.rs` en `Raster` niet met halve pixels voor de randen van vlakken: dan komen er naden.
- Laat beide manieren van loslaten staan.
