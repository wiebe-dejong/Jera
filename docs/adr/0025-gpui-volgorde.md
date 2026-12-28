# Wat GPUI in deze beurt niet kan, wacht tot erna

## Context

GPUI werkt een venster bij in één beurt. In die beurt is het venster zelf niet van buiten te bereiken, en maten en regels van het nieuwe beeld zijn er nog niet. Ook de volgorde waarin onderdelen een gebeurtenis krijgen, telt.

## Besluit

- **Stoppen** (`venster/afsluiten.rs`, `stop`): de vraag komt met `defer` pas na deze gebeurtenis, want het venster waarin ze gebeurt is dan niet te bereiken.
- **Een bestand openen** (`venster/bestandsboom.rs`, `klik_boom`): Documenten opent na de klik, met `defer`: het opent een venster, en dat kan niet midden in het bijwerken van dit venster.
- **Render-sleutel uit het menu** (`venster/render_regel.rs`, `RenderRegel::new`): het venster is nog bezig met de actie, dus de vraag om de sleutel komt met `defer`.
- **De eerste regel van een menu** (`venster/toetsenbord.rs`, `volg_boven`): die krijgt de focus na dit beeld, met `defer_in`, want tijdens het tekenen staan de regels er nog niet.
- **De gekozen tab in beeld** (`venster.rs`, `houd_tab_in_beeld`, `tabs_voor`): de tab schuift in beeld als hij verandert of de ruimte ervoor. De ruimte is pas na het tekenen bekend, dus dan volgt met `request_animation_frame` nog een keer.
- **Loslaten na het slepen van een rand** (`venster.rs`, `render`): `capture_any_mouse_up` en `on_mouse_up_out` zijn samen nodig om het loslaten overal te horen, ook buiten het venster.
- **De map onder een bestand uit Finder** (`venster.rs`, `on_drag_move::<ExternalPaths>`): deze zet `sleep_map` leeg voordat de mappen in de sessielijst hun eigen map zetten.
- **Het vlak bestand toevoegen** (`venster.rs`, `toevoegen_vlak`): het ligt over het venster, maar vangt de drop niet zelf. Die gaat naar wat eronder ligt.
- **Niet slepen tijdens het typen van een naam** (`venster/sessielijst.rs`, `sessie_blok`): de regel krijgt dan geen `on_drag`, want slepen selecteert dan tekst in het veld.

## Gevolgen

- Haal een `defer` hier niet weg omdat de code ook zonder lijkt te werken: het venster of de regel is er op dat moment nog niet.
- Geef `toevoegen_vlak` geen `on_drop`, en laat beide manieren om het loslaten te horen staan.
