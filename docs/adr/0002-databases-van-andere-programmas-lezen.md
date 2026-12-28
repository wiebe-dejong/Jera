# Databases van andere programma's alleen lezen, en fouten daarin opvangen

## Context

Oude gesprekken en artifacts van Codex, Antigravity en Gebo staan in hun eigen SQLite-databases. Jera beheert die niet, en het programma kan erin schrijven terwijl Jera leest. De metingen staan in `docs/onderzoek/codex-antigravity.md`, `docs/onderzoek/opencode.md` en `docs/onderzoek/poorten.md`.

## Besluit

- **`-readonly` of `immutable`** (`artifacts.rs`, `rijen`): sloot een programma zijn database netjes af, dan is er geen `-wal` en opent `sqlite3 -readonly` een database in de stand WAL niet. Met `immutable=1` lukt dat wel, maar dat slaat een `-wal` juist over. Daarom kiest Jera op het bestaan van `-wal`. In de test `uit_de_databases` (`oud.rs`) moeten `-wal` en `-shm` met de hand weg, omdat de sqlite3 van macOS ze laat staan.
- **Welke gesprekken tellen** (`oud.rs`, `DATABASES`): alleen die ik zelf voerde. Zonder titel, van een subagent of gearchiveerd telt niet mee. Codex noemt een gesprek van `codex exec` in `source`; Antigravity geeft er een van `agy -p` geen titel.
- **Een map die weg is** (`oud.rs`, `lees`): een gesprek in een map die er niet meer is, zoals een opgeruimde worktree, kan niet verder en staat niet in de lijst.
- **Artifacts van Gebo** (`artifacts.rs`, `gebo`): de eigen server van Gebo toont een artifact alleen met een wachtwoord, onder een link zonder adres. Alleen links die met `http` beginnen tellen mee.
- **Een fout stopt Jera niet** (`artifacts.rs`, `lees`): Jera leest elke paar seconden bestanden van andere programma's. Dat loopt door `crash::veilig`, zodat een fout daarin Jera niet stopt.

## Gevolgen

- Gebruik `immutable=1` nooit als er een `-wal` naast staat: dan mist Jera de nieuwste gegevens.
- Verandert een programma zijn schema, dan moeten de vragen in `DATABASES` mee.
