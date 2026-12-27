# Een sessie van buiten alleen stoppen als het nog hetzelfde proces is

## Context

Jera neemt een Claude-sessie uit een andere terminal over door haar proces te stoppen. macOS geeft een pid later opnieuw uit en de lijst in beeld kan verouderd zijn, dus een signaal kan bij een ander programma terechtkomen.

## Besluit

- **Wie een proces is** (`claude.rs`, `Proces`; `buiten.rs`, `Buiten::proces`): het pid en de starttijd samen zijn van één proces, ook als macOS het pid opnieuw uitgeeft. Jera neemt alleen precies het proces over dat in de lijst kwam.
- **Opnieuw controleren** (`buiten.rs`, `stop`): de lijst kan verouderd zijn. Voor het stoppen moet het nog hetzelfde proces zijn, nog Claude, en op een plek waar het mag.
- **Vlak voor het signaal** (`buiten.rs`, `stop`): het proces wordt nog een keer vergeleken, zodat er tussen de controle en `kill` niets anders zit. De `unsafe` is veilig omdat het één signaal is aan één proces dat net gecontroleerd is.
- **Rust** (`buiten.rs`, `in_rust`): alleen `idle` telt als rust. `shell` niet, want de achtergrondtaak stopt mee.
- **Waar een proces draait** (`buiten.rs`, `plek`): eerst de ouders, daarna `JERA_SESSIE` in de omgeving. Wat los van zijn ouder draait, zoals in tmux, heeft dat kenmerk nog in zijn omgeving.
- **De plek onthouden** (`buiten.rs`, `Lezer`): een proces verandert niet van plek, dus Jera zoekt die per proces één keer op.
- **Losse commando's** (`buiten.rs`, `Lezer::lees`): zonder terminal en zonder status is het een los commando, zoals `claude -p`. Dat staat niet in de lijst.
- **De thuismap** (`buiten.rs`, `root_van`; `oud.rs`, `lees` en `van_claude`): onder de thuismap ligt elk project. Daarom hoort daar alleen een sessie bij die in de thuismap zelf liep, niet een in een submap.
- **Een proces lezen** (`claude.rs`, `proces`; `terminal/shell.rs`, `voorgrond`): de `unsafe` rond `proc_pidinfo` is veilig omdat `proc_bsdinfo` alleen getallen bevat en macOS hoogstens `MAAT` bytes vult. Het antwoord telt alleen als er precies `MAAT` bytes gelezen zijn; bij een proces dat niet draait of van een andere gebruiker is, komt er niets terug.

## Gevolgen

- Zet niets tussen de laatste controle in `stop` en het signaal.
- Vergelijk een proces nooit alleen op zijn pid.
- De regel voor de thuismap staat op drie plekken; verander ze samen.
