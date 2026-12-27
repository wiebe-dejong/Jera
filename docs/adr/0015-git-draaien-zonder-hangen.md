# Git draait zonder vragen, met een tijdslimiet en in een eigen procesgroep

## Context

Jera start `git`, `gh` en `claude` zonder terminal. Een vraag om een wachtwoord, een hook of een verbinding die stilvalt zou het paneel laten hangen. Tegelijk werkt er vaak een sessie in dezelfde repo.

## Besluit

- **Nooit vragen, nooit eeuwig wachten** (`git/draai.rs`, `commando`): git mag niet om een wachtwoord vragen, spreekt Engels en krijgt geen instellingen van de gebruiker die de uitvoer veranderen. `soort` leest namelijk de Engelse foutteksten.
- **Vijftien minuten voor een actie** (`git/draai.rs`, `ACTIE`, 900 s): een hook kan alle tests draaien en een push kan groot zijn.
- **Eerst netjes stoppen** (`git/draai.rs`, `NETJES`, 3 s): na SIGTERM krijgt git tijd om zijn sloten op te ruimen, daarna volgt SIGKILL.
- **Eigen procesgroep** (`git/draai.rs`, `draai`): zo neemt stoppen ook ssh en een hook mee.
- **Veilig: signaal naar de groep** (`git/draai.rs`, `stop`): de `unsafe` `kill` gaat naar de eigen groep van een kind dat nog niet opgeruimd is. Het kind wordt pas opgeruimd als ook alles wat het startte weg is, zodat het nummer van hem blijft. Een hook die niet wil stoppen schrijft anders nog in de map terwijl ik opnieuw commit.
- **Einde van de uitvoer** (`git/draai.rs`, `draai`): de uitvoer gaat dicht zodra het programma klaar is, dus wachten op de uitvoer spaart slapen. Een kind van het programma kan de uitvoer openhouden. Daar wacht Jera na het einde hooguit een seconde op.
- **Ssh** (`git/draai.rs`, `naar_remote`): ssh mag ook niets vragen (`BatchMode=yes`), en een verbinding die stilvalt stopt na twee minuten. De opties gaan alleen mee als het programma op `ssh` eindigt, want een ander programma kent ze misschien niet.
- **Lezen zonder slot** (`git/draai.rs`, `vraag`): `GIT_OPTIONAL_LOCKS=0`, anders kan een commit in een sessie mislukken met `index.lock: File exists`.
- **Even wachten op een slot** (`git/draai.rs`, `doe_met`): houdt een ander `index.lock` vast, dan is meestal een sessie net met git bezig. Dat duurt vaak even, dus Jera probeert het tot vijf keer, met 400 ms ertussen.
- **Hulp bij geen toegang** (`git/draai.rs`, `Fout::commando`): via ssh helpt een sleutel, via https een login. De melding bepaalt welk commando het paneel toont.
- **Hooks niet in het logboek** (`git/draai.rs`, `noteer`): van een hook noteert Jera alleen dat hij mislukte, want hij kan code of een sleutel tonen.
- **Geen repo of een echte fout** (`git/lezen.rs`, `hoofd`): alleen `not a git repository (or any` betekent dat er geen repo is. Een repo van een ander of een kale repo is een fout met een reden.
- **Panic op de achtergrond** (`gitpaneel.rs`, `veilig`): een panic in het werk wordt een fout in beeld, en geen actie die blijft hangen.

## Gevolgen

- Een nieuw git-commando gaat door `vraag`, `doe` of `vraag_remote`, niet rechtstreeks door `Command`.
- Wie de taal van git verandert, breekt het herkennen van fouten.
- Verander de volgorde in `stop` niet: na `wait` kan het nummer van de groep van een ander zijn.
