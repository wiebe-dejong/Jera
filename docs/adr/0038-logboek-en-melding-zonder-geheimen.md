# Het logboek en een melding bevatten geen geheimen en geen namen

## Context

Het logboek helpt bij fouten, en een deel ervan komt in de tekst van Probleem melden. Die tekst kan op een openbare plek komen. Foutmeldingen van git en andere programma's kunnen sleutels, paden en namen bevatten.

## Besluit

- **Wat er in het logboek staat** (`logboek.rs`, `noteer`): alleen wat er misging, en alleen op deze Mac. Nooit wat er in een terminal staat, de inhoud van een bestand, een titel of een prompt.
- **Volgorde van de rondes** (`logboek.rs`, `schoon`): de patronen gaan na elkaar, want een geheim kan in de waarde van een andere naam staan. Eerst wat zelf zegt waar het ophoudt; wat tot de volgende spatie gaat, slokt anders alleen het begin op.
- **Liever niets dan een geheim** (`logboek.rs`, `schoon`): werkt een patroon niet, dan wordt de hele tekst `***`.
- **Rechten van een oud bestand** (`logboek.rs`, `open_eigen`): een bestand van een eerdere versie kan nog ruimere rechten hebben. Daarom zet Jera de rechten ook na het openen.
- **Dezelfde fout** (`logboek.rs`, `HERHAAL`): komt binnen 600 seconden niet nog een keer in het logboek. Wat Jera steeds opnieuw leest, zou het anders vullen.
- **Eén slot voor het hele schrijven** (`logboek.rs`, `noteer`): het slot op `LAATST` blijft vast tot het einde. Zo gaat het ook goed als twee threads tegelijk schrijven of van bestand wisselen.
- **Jera verstuurt niets** (`melden.rs`, `Melden`): het venster toont de tekst die gedeeld zou worden, zonder namen van projecten, branches, mensen en computers. De gebruiker plaatst hem zelf.
- **Geen tekst in het adres** (`melden.rs`, `ISSUE`): de knop opent een leeg formulier; de tekst van de melding gaat niet mee in het adres.
- **De aanroeper logt** (`melden.rs`, `meld`): `meld` mag vanuit elke thread en zet alleen een regel in beeld. De aanroeper zet de hele fout zelf in het logboek.
- **Niet op de main thread** (`melden.rs`, `maak_tekst`): de tekst maken vraagt git naar de branches en programma's naar hun versie, en dat kan lang duren.
- **Mappen erboven** (`melden.rs`, `Namen::lees`): ook de mappen boven een project tellen als naam, want die heten vaak naar een klant of bedrijf.
- **Gewone woorden blijven** (`melden.rs`, `GEWOON`): namen die van iedereen zijn en tussenvoegsels staan in elke zin. Die blijven staan, anders is een melding niet leesbaar.
- **Een jaartal is geen naam** (`melden.rs`, `Namen::probeer`): zonder deze uitzondering verdwijnt door een map "2026" het jaar uit elke regel van het logboek.
- **Eerst de paden** (`melden.rs`, `Namen::probeer`): in een naam kan van alles staan. Tussen aanhalingstekens is duidelijk waar een pad ophoudt. Anders telt alles tot de volgende `: ` mee, want een naam kan spaties hebben, en een woord erna met een `/` hoort nog bij het pad.
- **Twee keer vervangen** (`melden.rs`, `Namen::probeer`): twee namen naast elkaar delen het teken ertussen, dus één ronde mist de tweede naam.
- **Een naam die Jera niet kent** (`melden.rs`, `Namen::probeer`): wat tussen aanhalingstekens staat, of een `/` bevat zoals een branch, wordt ook vervangen.

## Gevolgen

- Zet nooit terminaltekst, titels, prompts of bestandsinhoud in `logboek::noteer`.
- De volgorde van de patronen in `schoon` en `probeer` hoort bij de werking; een andere volgorde kan een geheim laten staan.
