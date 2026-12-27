# Documenten gooit nooit ongevraagd tekst weg

## Context

Een sessie kan een bestand herschrijven terwijl ik het in Documenten bewerk. Beide kanten mogen niet zonder vraag verdwijnen. Het bewaren mag het bestand ook niet beschadigen.

## Besluit

- **Mijn wijzigingen gaan voor** (`documenten.rs`, `zet`): leest Jera een bestand opnieuw terwijl ik wijzigingen heb die niet bewaard zijn, dan blijft de tab zoals hij is en gaat alleen `buiten` aan. Zonder wijzigingen krijgt ook de editor de nieuwe tekst.
- **Geen editor met oude tekst** (`documenten.rs`, `zet`): is het bestand weg, onleesbaar of niet meer te bewerken, dan verdwijnt ook de editor.
- **Kijken vlak voor het schrijven** (`documenten/bewerk.rs`, `bewaar`): Jera leest eerst wat er nu op schijf staat. Veranderde dat, dan komt de vraag, ook als `kijk` het nog niet zag. Is het bestand weg, dan is er niets om te overschrijven en schrijft Jera gewoon. Dit gebeurt op de main thread; dat mag omdat een bestand dat ik kan bewerken klein is (`MAX_BEWERK`, 2 MB).
- **Niet te bewerken** (`documenten.rs`, `uit_bytes`, `Doc::tekst`): tekst die geen UTF-8 is of te groot is, is alleen te lezen. `Doc::tekst` is dan leeg, en ook zolang het bestand niet gelezen is; zonder die tekst komt er geen editor.
- **Kapotte json** (`documenten.rs`, `uit_bytes`): blijft wel te bewerken, anders is ze hier niet te maken.
- **Geen voorkeur bij de vraag over overschrijven** (`documenten/bewerk.rs`, `dialoog`; `dialoog.rs`, `Begin::Geen`): veranderde het bestand op schijf, dan gooit elk antwoord iets weg. Geen knop krijgt dan de focus en ik kies zelf.

## Gevolgen

- Verhoog `MAX_BEWERK` niet zonder het lezen en schrijven in `bewaar` van de main thread te halen.
- Zet `Doc::tekst` nooit op de tekst van een bestand dat bij het bewaren zou veranderen, zoals Latin-1.
