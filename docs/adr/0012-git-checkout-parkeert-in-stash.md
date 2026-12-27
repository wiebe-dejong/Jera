# Een checkout parkeert niet-gecommit werk in git stash en gooit niets weg

## Context

Het git-paneel wisselt van branch terwijl er nog werk in de map kan staan. Een wissel kan halverwege mislukken, en git zegt niet altijd wat er gebeurde. Er mag nooit werk verdwijnen.

## Besluit

- **Geen verlies** (`git/acties.rs`): niets in dit bestand gooit werk weg. Wat niet gecommit is blijft in de map of in `git stash`, en een branch gaat alleen weg als hij nog precies is wat het paneel liet zien.
- **Herkennen aan het bericht** (`git.rs`, `PARKEER` en `geparkeerd_bij`): Jera parkeert met het bericht `jera`. `git stash` maakt er zelf `On <branch>: jera` van, dus de constante is `: jera` en de branch staat ervoor.
- **Verkeerde branch in het bericht** (`git/acties.rs`, `onder_branch`): in een repo met een submodule zet git (2.39.5) soms de branch van de submodule in het bericht. Het werk zou dan op een andere branch terugkomen. Jera vergelijkt daarom na het parkeren het bericht met de branch. Klopt het niet, dan maakt hij een nieuwe commit met dezelfde inhoud en ouders, zet die in `git stash` en haalt pas daarna de oude weg. `git stash store` met dezelfde commit doet niets als die al bovenaan staat, vandaar een nieuwe. Lukt het niet, dan zet Jera het werk terug en wisselt hij niet.
- **Niet bij een lopende merge** (`git/acties.rs`, `checkout`): er is geen checkout zolang er een merge loopt, want `git stash` zou die merge vergeten.
- **Niet vanaf een losse commit met werk** (`git/acties.rs`, `checkout`): zonder branch is er niets om bij te parkeren, en een losse commit die nergens anders staat verdwijnt uit beeld. Dan komt `Soort::Los`.
- **Parkeren mislukt halverwege** (`git/acties.rs`, `checkout`): is er dan al een stash en is de map leeg, dan zet Jera hem terug. Staan de wijzigingen er nog, dan krijgt de stash de naam van een kopie.
- **Staat de losse commit ergens** (`git/acties.rs`, `checkout`): Jera vraagt welke branch of tag de commit bevat, met `for-each-ref --contains`. Een kapotte ref, zoals een lege `origin/HEAD`, slaat git daarbij over. Zo telt alleen een ref die de commit echt bevat, en zonder zo'n ref komt `Soort::Los`. `rev-list --not --remotes` stopt op een kapotte ref met een fout, ook als de commit gewoon op een branch staat.
- **Eerst alles lezen** (`git/acties.rs`, `checkout`): of de branch hier of op de remote staat zoekt Jera op voor het parkeren. Mislukt dat, dan is er nog niets veranderd.
- **Leesfout na het parkeren** (`git/acties.rs`, `checkout`): is de stash dan niet te lezen, dan wisselt Jera niet en toont hij de fout. Hij weet dan niet of het werk bij de goede branch staat. Het blijft in `git stash`.
- **Mislukte hook na de wissel** (`git/acties.rs`, `checkout`): `git switch` geeft ook een fout als de wissel lukte en daarna de `post-checkout`-hook mislukte. Jera kijkt daarom op welke branch de map staat, haalt het geparkeerde werk van die branch terug en meldt `Soort::HookDaarna`.
- **Ergens anders beland** (`git/acties.rs`, `checkout`): na een mislukte wissel komt het werk alleen terug als de map nog op de oude branch staat. Anders blijft het geparkeerd bij zijn eigen branch.
- **Terugzetten met een conflict** (`git/acties.rs`, `zet_terug`): eerst met `--index`, zodat ook terugkomt wat klaargezet was. Mislukt het en is de map toch veranderd, dan staat een deel er al met de conflicten erin. Nog een keer terugzetten zou het dubbel doen, dus de stash blijft als kopie en krijgt een andere naam.
- **Submodule telt niet mee** (`git/acties.rs`, `zet_terug`): de stand voor en na kijkt net als `wijzigingen` niet in een submodule. `git stash` raakt de bestanden daarin niet aan, en een kapotte submodule zou het terugzetten anders altijd tegenhouden.
- **Stand onleesbaar na het terugzetten** (`git/acties.rs`, `zet_terug`): Jera weet dan niet of de map veranderde. De stash houdt zijn naam en de fout van het terugzetten komt in beeld.
- **Kopie die niet vanzelf terugkomt** (`git/acties.rs`, `hernoem_stash`): de nieuwe naam `On <branch>: jera conflict` herkent Jera niet meer als geparkeerd. De inhoud blijft bewaard. Vooraf gaat de hash naar het logboek: staat de stash straks toch nergens meer, dan is hij daarmee terug te halen.
- **Zelf terugzetten** (`git/acties.rs`, `haal_terug`; `gitpaneel/menu.rs`, `acties`): bij een checkout in Jera komt geparkeerd werk vanzelf terug. Wissel ik in de terminal, dan niet, en daarom heeft het menu `zet terug`. Hernoem ik een branch, dan is het werk nog te bereiken via `Repo::wees`.
- **Bezette index bij stash** (`git/draai.rs`, `doe_een_keer`): `git stash` zegt niets als een ander de index vasthoudt. Is de melding leeg en bestaat `index.lock`, dan maakt Jera zelf de melding `Unable to create '...': File exists.`, zodat het als `Soort::Slot` telt.
- **Aantal bestanden in een stash** (`git/lezen.rs`, `lees_stash`): minstens een, want een oudere git kent `--include-untracked` niet bij `git stash show`. Is één stash niet te lezen, dan telt hij als een en probeert Jera het de volgende keer opnieuw. De rest van het paneel gaat door.

## Gevolgen

- Verander het bericht van de stash niet: bestaande stashes van gebruikers worden dan niet meer herkend.
- Controleer na elke mislukte git-stap de echte stand van de map. De foutcode van git is niet genoeg.
- De tests in `git/tests.rs` met echte repo's dekken deze gevallen.
