# Een gesprek-id uit sessies.json wordt eerst gecontroleerd

## Context

`sessies.json` staat op schijf en kan kapot of aangepast zijn. Wat Jera eruit leest, komt deels in een commando terecht.

## Besluit

- **Het gesprek-id** (`herstart.rs`, `lees`): het id gaat mee in een commando voor de shell. Alleen een id dat door `is_id` komt telt; anders komt de sessie terug zonder gesprek.

## Gevolgen

- Haal de controle met `is_id` niet weg en verruim haar niet zonder naar het startcommando in `Soort::commando` te kijken.
