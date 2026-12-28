# De focus is altijd ergens, en wat bovenop ligt houdt hem

## Context

Zonder focus komt er in het venster geen enkele toets aan. Er kan van alles over de terminal liggen: een menu, de lade, Openen of een dialoog. Verdwijnt een van die dingen, of het onderdeel dat de focus had, dan moet de focus op de goede plek terugkomen.

## Besluit

- **Terminal krijgt de focus via één functie** (`venster.rs`, `Jera::focus`): hij geeft de gekozen sessie de focus, en een sessie die net klaar was, heb ik daarmee gezien. Openen houdt de focus tot het dichtgaat, en een dialoog ook.
- **Het venster zelf als vangnet** (`venster/toetsenbord.rs`, `Toetsen::venster`): is er geen terminal, dan krijgt het venster de focus, want zonder focus komt er geen toets aan.
- **Volgorde als de focus wegvalt** (`venster/toetsenbord.rs`, `on_focus_lost` in `Toetsen::new`): eerst de dialoog die openstaat, dan waar de focus voor die dialoog was, dan het zoekveld van Openen, dan de lade of het menu, en anders de terminal. De lade staat ertussen omdat er iets in kan stoppen terwijl ze open is: dan houdt ze de toetsen.
- **Dialoog die net dichtging** (`venster/toetsenbord.rs`, `on_focus_lost`): een focus telt alleen als de actie `NaarTerminal` daar te vinden is. Die actie is alleen in dit venster te vinden, dus zo valt een focus af die er niet meer in staat.
- **Teruggeven na een keuze** (`venster/toetsenbord.rs`, `Jera::volg_boven`): gaat een menu of de lade dicht, dan gaat de focus alleen terug als hij nog in dat vak staat. Koos ik iets, dan staat hij al waar hij hoort.
- **Een vraag die niet meer geldt** (`venster.rs`, `render`): `Bovenop::stoppen` gaat bij elk beeld uit als geen enkele sessie nog bezig is. Dan is er geen vraag meer, en ook niets wat toetsen vangt.
- **Eén vraag tegelijk** (`venster/afsluiten.rs`, `open_vraag`): Jera stoppen gaat voor een tab sluiten, en dat voor een sessie overnemen. De knoppen van elke vraag roepen `antwoord` aan; tekenen en antwoorden kijken allebei naar `open_vraag`, zodat een knop nooit een andere vraag beantwoordt dan die in beeld staat.
- **Een klik ernaast** (`venster.rs`, `on_any_mouse_down` met `prevent_default`): die laat de focus waar hij is.
- **Een klik in het naamveld** (`venster/naamveld.rs`, `naam_invoer`): die stopt daar, want het is geen klik op de regel eronder.
- **Sneltoetsen van het venster** (`venster/toetsenbord.rs`, `toetsen_van_venster`): ze hangen aan het vak om alles heen, zodat ze ook werken als de focus op een melding onderaan staat. Het vak van een dialoog ligt over alles heen: staat er een open, dan doen ze niets.
- **De lade niet onder Openen** (`venster/toetsenbord.rs`, `ToonPoorten` in `toetsen_van_venster`): de sneltoets doet niets zolang Openen openstaat, want de lade pakt de focus en Openen ligt erboven.

## Gevolgen

- Geef de terminal de focus via `Jera::focus`, niet met `window.focus`: anders pakt hij hem af van Openen of een dialoog.
- Een nieuwe vraag met `vraag_vak` hoort in `Vraag` en `open_vraag`.
- Een nieuwe laag over het venster hoort in `Bovenop`, in `Jera::boven` en in de volgorde van `on_focus_lost`.
