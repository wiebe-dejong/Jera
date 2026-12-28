# Jera vangt zelf op dat macOS de app stopt

## Context

Het Dock en uitloggen stoppen een app buiten de menubalk om, en GPUI luistert daar niet naar. Jera moet dan toch eerst kunnen vragen of het mag, en de tabs en sessies moeten na de herstart terugkomen.

## Besluit

- **Een eigen methode op de klasse van GPUI** (`venster/afsluiten.rs`, `luister_naar_macos`): Jera voegt `applicationShouldTerminate:` toe aan `GPUIApplicationDelegate`. macOS roept `mag_stoppen` aan buiten GPUI om; daarom staat de app in de thread-local `APP`. Het antwoord is 1 voor ja en 0 voor nee.
- **Veiligheid van die methode** (`venster/afsluiten.rs`, `luister_naar_macos`): de `unsafe` is veilig omdat `mag_stoppen` de vorm heeft die bij deze naam en de typen `Q@:@` hoort.
- **Het venster dicht** (`venster/afsluiten.rs`, `volg_afsluiten`): met het venster stopt ook Jera. Eerst komt de vraag over de sessies, dan die naar wat in Documenten niet bewaard is. Mag het dicht, dan gaat `MAG` aan, zodat dezelfde vraag niet nog eens komt. GPUI houdt per venster maar één `on_window_should_close` vast: een tweede vervangt deze.
- **Sessies die bij het afsluiten stoppen** (`venster/herstel.rs`, `volg_wijzigingen`; `venster.rs`, `Jera::afsluiten`): die blijven in het bestand staan, want ze komen juist wel terug. Jera bewaart eerst en zet dan `afsluiten` aan; daarna bewaart ze niets meer.
- **Niet bewaren tijdens het slepen** (`venster/herstel.rs`, `bewaar_sessies`; `venster.rs`, `bewaar_breedtes`): zolang ik een rand versleep, bewaart Jera niet bij elke stap van de muis. De verdeling van twee terminals staat bij de tab en niet bij de breedtes; de `notify` bij het loslaten zorgt dat ze dan wel bewaard wordt.
- **Het rode knopje naspelen** (`venster/teststappen.rs`, stap `sluitvenster`): `performClose:` komt pas na de stap, want macOS vraagt het venster dan meteen iets. De `unsafe` is veilig: het gebeurt op de main thread, en een venster kent `performClose:`.
- **De herstart van een update naspelen** (`venster/update_regel.rs`, `test_stap`): de stap `herstart` doet alleen iets als er een update klaarstaat. Na de herstart staat er niets meer klaar; anders bleef een proef herstarten.

## Gevolgen

- Verander je de vorm van `mag_stoppen`, dan moeten de typen in `class_addMethod` mee.
- Heet de klasse van GPUI na een update anders, dan komt er bij het Dock en uitloggen geen vraag meer, zonder foutmelding.
- Zet `afsluiten` niet aan voor het laatste bewaren.
