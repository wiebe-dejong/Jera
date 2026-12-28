# Een poort hoort bij de sessie die hem startte, via de omgeving van het proces

## Context

Een server komt vaak los van de sessie die hem startte, dus de procesboom zegt niet genoeg. Programma's wissen soms hun omgeving, en apps en Docker openen poorten die niet van een sessie zijn. De metingen staan in `docs/onderzoek/poorten.md`.

## Besluit

- **Een eigen kenmerk per terminal** (`poorten.rs`, `VARIABELE`): elke terminal krijgt `JERA_SESSIE` mee. Alles wat daarin start erft hem, ook als het loskomt van zijn ouder.
- **Vorm van het kenmerk** (`poorten.rs`, `kenmerk`): het pid van Jera, een volgnummer en de map, zoals `812-3:/Users/x/webshop`. Er staan geen spaties in, zodat hij in `ps -E` ook te lezen is.
- **Kenmerk of gesprek** (`poorten.rs`, `Poort::sessie`): dit is het kenmerk van een terminal of het id van het gesprek. Het id van het gesprek blijft hetzelfde als het gesprek wordt voortgezet, ook na een herstart van Jera.
- **Eerst de terminal** (`poorten.rs`, `Omgeving::sessie`): een gesprek-id kan van een programma eromheen komen, dus het kenmerk gaat voor. Daarna telt een gesprek dat na een herstart is voortgezet.
- **Volgorde van de gesprek-id's** (`poorten.rs`, `GESPREKKEN`): elk programma geeft zijn eigen variabele mee aan de commando's die het draait. `Omgeving::gesprekken` heeft dezelfde volgorde, en `sessie` leest plek 0 als Claude Code.
- **Een andere Jera** (`poorten.rs`, `Omgeving::sessie`): een terminal van een andere Jera die nog draait, zoals de test-Jera, is niet gestopt.
- **Gestopt of niet te weten** (`poorten.rs`, `Omgeving::sessie`): van Codex, Gebo en Antigravity buiten Jera is niet te weten of de sessie gestopt is. Daarvoor meldt Jera dus geen gestopte sessie.
- **Anders de ouder** (`poorten.rs`, `Boom::herkomst`): een proces dat zijn naam overschrijft, zoals next-server, wist zijn omgeving. Die van een programma van macOS, zoals zsh, geeft macOS niet. Dan telt een ouder, tot en met de shell van de terminal of Claude Code zelf.
- **Een app is geen server** (`poorten.rs`, `is_app`): een app die vanuit een sessie is geopend, zoals Raycast, erft de omgeving ook, maar is geen server van die sessie. Python draait zelf vanuit `Python.framework/…/Python.app` en is geen app.
- **Eigen poorten van een programma** (`poorten.rs`, `is_programma`): Codex, `gebo serve` en Antigravity luisteren zelf ook. Die poorten tellen niet.
- **Werkers** (`poorten.rs`, `zonder_werkers`): luisteren een proces en zijn ouder op dezelfde poort, zoals een server met werkers, dan telt de ouder.
- **macOS en apps** (`poorten.rs`, `zonder_mac`): de poorten van macOS zelf (AirPlay in ControlCenter, rapportd) en van een app (Raycast Backend, met Raycast als ouder) tellen niet, tenzij een sessie ze startte. Zoek daarvoor niet op `.app/`, want Python draait vanuit `Python.app`.
- **Docker** (`poorten.rs`, `DOCKER_APP` en `lees`): poorten van containers opent Docker Desktop zelf, met `com.docker.backend`. Die tellen wel. Het proces achter zo'n `Poort` is dan Docker zelf, dus stoppen gaat met `stop_container`.
- **Docker antwoordt soms nooit** (`poorten.rs`, `DOCKER_WACHT`): is de daemon er niet, dan antwoordt `docker` soms nooit. Jera wacht hoogstens 10 seconden.
- **Nooit wachten op Docker** (`poorten.rs`, `containers`): Jera vraagt het op een eigen thread, als er iets veranderde of na 60 seconden, en geeft intussen wat al bekend is.
- **Een container stoppen** (`poorten.rs`, `stop_container`): Docker geeft een container tien seconden om zelf te stoppen, dus Jera wacht langer dan dat.
- **Een oud pid-bestand** (`poorten.rs`, `lees_browsers`): het bestand van agent-browser kan zijn blijven staan terwijl het pid nu van iets anders is. Daarom controleert Jera ook het commando.
- **Uitvoer die open blijft** (`proces.rs`, `uitvoer`): een kind van een programma kan de uitvoer openhouden. Daar wacht Jera na het stoppen hoogstens 1 seconde op.
- **Kleuren van een plaatje** (`poorten.rs`, `plaatje`): GPUI wil BGRA. Daarom wisselt Jera rood en blauw, ook al heet het type `RgbaImage`.

## Gevolgen

- Een nieuwe variabele in `GESPREKKEN` komt achteraan; plek 0 blijft Claude Code.
- Stop een poort met een container nooit via zijn proces, want dat is Docker zelf.
- Een nieuw programma dat zelf luistert, moet in `is_programma`.
