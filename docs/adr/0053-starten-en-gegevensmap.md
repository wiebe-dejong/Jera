# De start van Jera heeft een vaste volgorde

## Context

Bij de start kiest Jera zijn gegevensmap, kijkt of er al een Jera draait, laat de updater zijn werk doen en opent dan pas het venster. Een andere volgorde kan de echte gegevens raken of een update verkeerd tellen.

## Besluit

- **`JERA_GEGEVENS` is absoluut** (`main.rs`, `proefmap`, `beantwoord_vraag`): hiermee probeer ik een build naast de gewone Jera; hij bewaart alles daar en werkt zichzelf niet bij. Een relatief pad telt niet, want een sessie heeft een andere map. Jera stopt dan met een fout, want een onbruikbare waarde mag niet stil bij de echte gegevens uitkomen.
- **`--version`** (`main.rs`, `beantwoord_vraag`): noemt alleen de versie en stopt. De updater vraagt dit aan een nieuwe build voor hij hem neerzet.
- **Kenmerken van Claude Code weg** (`main.rs`, `wis_kenmerken_van_claude`): Jera haalt `CLAUDECODE` en alles wat met `CLAUDE_CODE_` begint uit de omgeving. Start Jera vanuit een Claude-sessie, dan erven de sessies anders de kenmerken van die sessie en bewaart Claude Code hun gesprek niet.
- **Omgeving veranderen** (`main.rs`, `wis_kenmerken_van_claude`, `remove_var`): de `unsafe` is veilig omdat er op dat moment nog geen andere thread draait.
- **Eerst `enkel`, dan de updater** (`main.rs`, `main`, `enkel::neem`): de updater telt een start en plaatst een versie, en dat mag een tweede Jera niet doen.
- **Het slot blijft vast** (`main.rs`, `main`, `_slot`): de variabele houdt het slot tot Jera stopt.
- **Eerst de toetsen, dan het menu** (`main.rs`, `documenten::init`, `instellingen::init`): het menu toont de sneltoetsen, dus die moeten al bestaan.
- **Letter laden** (`main.rs`, `laad_letters`, `add_fonts`): lukt het laden van JetBrains Mono niet, dan tekent macOS met een andere letter. Jera draait dan door en zet de fout in het logboek.
- **Documenten bij het sluiten** (`main.rs`, `on_window_should_close`): ook als het hoofdvenster dichtgaat, vraagt Jera naar wat in Documenten niet bewaard is.
- **Dock-icoon** (`main.rs`, `dock_icoon`): de `unsafe` is veilig omdat het `NSImage` geldig is en de aanroep op de main thread gebeurt (`MainThreadMarker`).

## Gevolgen

- Start geen thread voor `wis_kenmerken_van_claude`.
- Zet niets dat gegevens schrijft of de updater raakt voor `enkel::neem`.
