# De stand en het gesprek uit OSC 7501 en de titel halen

## Context

Codex, Antigravity en Gebo hebben geen sessiebestand zoals Claude Code. Wat ze doen is te zien aan de stuurcode OSC 7501 en aan de terminaltitel. De metingen staan in `docs/onderzoek/osc-7501.md` en `docs/onderzoek/codex-antigravity.md`.

## Besluit

- **De vraag beantwoorden** (`osc7501.rs`, `ANTWOORD`): zonder antwoord op de vraag of de terminal de code kent, melden Claude Code en Antigravity niets.
- **Meldingen met een `id`** (`osc7501.rs`, `lees`): die gaan over een onderdeel van de sessie, zoals een subagent, en tellen niet mee voor de stand. Bij Gebo is het id dat van het gesprek. Een onbekende stand telt ook niet.
- **Codex zonder melding** (`codex.rs`, `stand`): dan telt de titel. Zonder titel staat Codex nog op een scherm bij de start. Een vraag en een verzoek om toestemming hebben dezelfde titel, dus beide worden toestemming.
- **Het begin van het id** (`codex.rs`, `draad`): Codex kapt het id in de titel af, zoals `… | 01a2a8cf-…...`. Een id is een UUID met een tijd voorop, dus dit begin heeft er maar één.
- **Het hele id** (`codex.rs`, `gesprek`): dat komt uit het bestand van het gesprek. Zolang er niets getypt is, bestaat dat bestand niet en is er geen id. Voor een subagent geldt het id van de sessie waar hij bij hoort.
- **De map van de dag** (`codex.rs`, `dagen`): een id van versie 7 begint met de tijd waarop het gesprek begon, en daaruit volgt de map. De dagen ernaast tellen mee, voor een Mac die intussen in een andere tijdzone staat.
- **Volgorde van de standen** (`status.rs`, `Status`): van dringend naar niet dringend. De afgeleide `Ord` maakt de kleinste de dringendste, en een tab toont de kleinste van zijn sessies.
- **Wat een schermlezer zegt** (`status.rs`, `Status::gezegd`): "klaar" in plaats van "idle", omdat "idle" in een Nederlandse zin niet te verstaan is.

## Gevolgen

- Zet de varianten van `Status` niet in een andere volgorde zonder de tabs en de lijst na te kijken.
- Verandert de afkapping van het id in Codex, dan werkt het terugvinden van gesprekken niet meer.
