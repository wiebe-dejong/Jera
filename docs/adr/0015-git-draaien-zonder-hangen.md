# Git draait zonder vragen, met een tijdslimiet en in een eigen procesgroep

## Context

Jera start `git`, `gh` en `claude` zonder terminal. Een vraag om een wachtwoord, een hook of een verbinding die stilvalt zou het paneel laten hangen. Tegelijk werkt er vaak een sessie in dezelfde repo.

## Besluit

- **Nooit vragen, nooit eeuwig wachten** (`git/draai.rs`, `commando`): git mag niet om een wachtwoord vragen, spreekt Engels en krijgt geen instellingen van de gebruiker die de uitvoer veranderen. `soort` leest namelijk de Engelse foutteksten.
- **Vijftien minuten voor een actie** (`git/draai.rs`, `ACTIE`, 900 s): een hook kan alle tests draaien en een push kan groot zijn.
- **Eerst netjes stoppen** (`git/draai.rs`, `NETJES`, 3 s): na SIGTERM krijgt git tijd om zijn sloten op te ruimen, daarna volgt SIGKILL.
- **Eigen procesgroep** (`git/draai.rs`, `draai`): zo neemt stoppen ook ssh en een hook mee. Daarom gaat git niet door `uitvoer` in `proces.rs`: dat stopt alleen het programma zelf, met SIGKILL.
- **Veilig: signaal naar de groep** (`git/draai.rs`, `stop`): de `unsafe` `kill` gaat naar de eigen groep van een kind dat nog niet opgeruimd is. Het kind wordt pas opgeruimd als ook alles wat het startte weg is, zodat het nummer van hem blijft. Een hook die niet wil stoppen schrijft anders nog in de map terwijl ik opnieuw commit.
- **Einde van de uitvoer** (`git/draai.rs`, `draai`): de uitvoer gaat dicht zodra het programma klaar is, dus wachten op de uitvoer spaart slapen. Een kind van het programma kan de uitvoer openhouden. Daar wacht Jera na het einde hooguit een seconde op.
- **Ssh** (`git/draai.rs`, `naar_remote`): ssh mag ook niets vragen (`BatchMode=yes`), en een verbinding die stilvalt stopt na twee minuten. De opties gaan alleen mee als het programma op `ssh` eindigt, want een ander programma kent ze misschien niet.
- **Lezen zonder slot** (`git/draai.rs`, `vraag`): `GIT_OPTIONAL_LOCKS=0`, anders kan een commit in een sessie mislukken met `index.lock: File exists`.
- **Geen antwoord of een fout** (`git/draai.rs`, `lees` en `zoek`): `lees` geeft een fout als git niet start, te lang duurt of met een foutcode stopt. Bij `config --get`, `rev-parse --verify -q`, `symbolic-ref -q` en `merge-base` betekent code 1 dat er niets is, en daarvoor is `zoek`. De code beslist en niet een lege foutuitvoer, want git schrijft daar ook waarschuwingen in.
- **Namen met `-z`** (`git/draai.rs`, `lees_rij`): `lees` haalt spaties en regeleinden rond het antwoord weg, maar een bestandsnaam mag met een spatie beginnen. Een lijst met `-z` gaat daarom door `lees_rij`.
- **Een leesfout gaat door** (`git/acties.rs`, `git/lezen.rs`): een lege lijst zou anders tellen als "geen stash" of "geen merge bezig". Alleen waar niets van het antwoord afhangt vangt de aanroeper hem op: de eerdere berichten voor Claude, de tekst van een fout en of er een hook staat.
- **Even wachten op een slot** (`git/draai.rs`, `doe_met`): houdt een ander `index.lock` vast, dan is meestal een sessie net met git bezig. Dat duurt vaak even, dus Jera probeert het tot vijf keer, met 400 ms ertussen.
- **Klonen gaat er niet door** (`openen.rs`, `kloon_in`): er is nog geen map om git in te starten, `gh` start git zelf, en een grote repo mag langer duren dan een actie. Wat het klonen dan wel begrenst staat in ADR 0051.
- **Een melding vraagt git zelf** (`melden.rs`, `vraag_git`): die leest alleen namen om ze weg te halen uit wat er verstuurd wordt.
- **Naar de laptop zonder tijdslimiet** (`laptop.rs`, `git`): die gebruikt `commando` en `draai`, met het ssh-commando van `laptop.rs`. Waarom een kopie geen limiet heeft staat in ADR 0040.
- **Hulp bij geen toegang** (`git/draai.rs`, `Fout::commando`): via ssh helpt een sleutel, via https een login. De melding bepaalt welk commando het paneel toont.
- **Hooks niet in het logboek** (`git/draai.rs`, `noteer`): van een hook noteert Jera alleen dat hij mislukte, want hij kan code of een sleutel tonen.
- **Geen repo of een echte fout** (`git/lezen.rs`, `hoofd`): alleen `not a git repository (or any` betekent dat er geen repo is. Een repo van een ander of een kale repo is een fout met een reden.
- **Panic op de achtergrond** (`gitpaneel.rs`, `veilig`): een panic in het werk wordt een fout in beeld, en geen actie die blijft hangen.

## Gevolgen

- Een nieuw git-commando gaat door `lees`, `lees_rij`, `zoek`, `vraag`, `doe` of `vraag_remote`, niet rechtstreeks door `Command`. De uitzonderingen staan hierboven.
- Wie de taal van git verandert, breekt het herkennen van fouten.
- Verander de volgorde in `stop` niet: na `wait` kan het nummer van de groep van een ander zijn.
