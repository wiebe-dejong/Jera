# Jera

Mac-app (Rust, GPUI) om Claude Code-sessies in te draaien en te overzien.

- `SPEC.md` zegt wat besloten is, `docs/adr/` waarom de code zo is, `docs/design-system/` hoe het eruitziet. Lees wat over je onderdeel gaat voor je het verandert. "Ik" is daar de maker van Jera.
- `CONTRIBUTING.md` heeft de commando's, de codestijl en de proefomgeving. `app/controle.sh` moet slagen.
- Geen commentaar in code, ook geen docstring. Een reden die de code niet laat zien, komt in een ADR.
- Verandert het hoofdvenster zichtbaar, dan ook de film (`app/proef/film/maak.sh <lege werkmap> <map voor de film>`) en de beelden in `docs/`.

## Grenzen

- Probeer dingen uit in een debug-build of in `app/proef/`: die laten de gegevens van de echte Jera met rust (`~/Library/Application Support/Jera`).
- `app/bundel.sh` zonder map vervangt de Jera in `/Applications`.
- `app/uitbrengen.sh` zet een release openbaar op GitHub en is alleen voor de beheerder, met de privésleutel bij `app/update.pub`. Een build met `updateproef` gaat nooit naar buiten.
- In het logboek komen geen geheimen. De sleutel van Render staat in de sleutelhanger.
- Een klik op een bestand gaat altijd door `documenten/pad.rs`: wat iets kan starten, gaat alleen naar Finder.
