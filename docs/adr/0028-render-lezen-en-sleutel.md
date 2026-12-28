# De stand van Render is eerlijk, en een oud antwoord telt niet

## Context

Jera leest Render op de achtergrond met een sleutel uit de sleutelhanger. Tijdens een verzoek kan de sleutel wisselen of het venster ervoor dichtgaan, en zonder internet mislukt het lezen steeds.

## Besluit

- **Antwoord op een vorige sleutel** (`venster/render_regel.rs`, `RenderRegel::ronde`): `ronde` telt op bij een andere sleutel, en een antwoord op de vorige telt niet meer.
- **Welk venster vroeg het** (`venster/render_regel.rs`, `met_sleutelhanger`): elk venster heeft een eigen invoerveld, dus aan het id daarvan ziet Jera of het nog hetzelfde venster is. Een venster dat later openging is een ander.
- **De sleutelhanger beslist** (`venster/render_regel.rs`, `met_sleutelhanger`): wat daarin staat geldt, ook als het venster intussen dichtging.
- **Een geweigerde sleutel** (`venster/render_regel.rs`, `RenderRegel::bewaard`): `bewaard` blijft waar zolang er een sleutel in de sleutelhanger staat, ook als Render hem niet meer kent. Zo is hij nog te verwijderen.
- **Een verouderde stand** (`venster/render_regel.rs`, `beurt`, `oud_getoond`): die moet ook zo in beeld komen, één keer. Er komt dan geen nieuw antwoord dat het venster opnieuw laat tekenen.
- **Fouten in het logboek** (`venster/render_regel.rs`, `verwerk`): alleen de eerste van een rij, want zonder internet gaat het steeds mis.
- **De commit die live staat** (`venster/render_regel.rs`, `service_vak`): alleen bij de stand live is dat vanzelf de commit van de laatste deploy. In elke andere stand staat er `live:` voor.
- **Een service die weg is** (`venster/render_regel.rs`, `lees`): `Fout::Weg` betekent dat hij intussen bij Render is verwijderd. Die service valt weg; de rest wordt gewoon gelezen.

## Gevolgen

- Verwijder `ronde` of de vergelijking van het invoerveld niet: dan kan een oud antwoord een nieuwe sleutel of een nieuw venster raken.
- `bewaard` en `api` zijn niet hetzelfde.
