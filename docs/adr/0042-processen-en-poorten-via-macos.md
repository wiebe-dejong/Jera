# Jera vraagt poorten en processen rechtstreeks aan macOS

## Context

Jera toont welke poorten open staan en kan die processen stoppen. macOS gebruikt een pid later opnieuw, en de gegevens komen uit C-structs en ruwe bytes. Een vergissing kan het verkeerde proces stoppen of geheugen lezen dat niet klopt.

## Besluit

- **Een proces is pid en begin** (`poorten.rs`, `Proces`): macOS geeft een pid later aan een ander proces. Aan het moment waarop het begon is te zien of het nog hetzelfde is. Is het proces weg of van een andere gebruiker, dan is er geen `Proces`.
- **Stoppen** (`poorten.rs`, `stop`): `leeft` zag het proces net nog, en alleen dat ene pid krijgt het signaal, geen groep.
- **`pidinfo` alleen met getallen** (`proces.rs`, `pidinfo`): `T` moet een C-struct van alleen getallen zijn die bij `soort` hoort. macOS schrijft hoogstens `maat` bytes, en nul is een geldige waarde voor elk veld. Het antwoord telt alleen als er precies `maat` bytes gelezen zijn; het is leeg als het proces er niet meer is of Jera het niet mag weten.
- **Ouders van elk proces** (`poorten.rs`, `KortInfo`): `proc_bsdshortinfo` uit `sys/proc_info.h` geeft macOS van elk proces, ook van een andere gebruiker.
- **Gestopt maar nog niet opgehaald** (`poorten.rs`, `SZOMB`): dit is de status van een proces dat gestopt is, maar waar zijn ouder nog niet naar keek. Zo'n proces telt niet mee.
- **Ruimte in de lijst met processen** (`poorten.rs`, `processen`): er kunnen processen bij komen tussen het tellen en het lezen, dus de lijst krijgt 64 plekken extra. De tweede aanroep is veilig omdat de maat die van `pids` is.
- **Lijst met open bestanden** (`poorten.rs`, `luisteraars`): zonder buffer zegt macOS hoeveel er zijn, met wat ruimte erbij. Daarna is de maat die van `fds`.
- **Vaste plekken in `socket_fdinfo`** (`poorten.rs`, `SOCKET_FDINFO`): de struct uit `sys/proc_info.h` is 792 bytes. De soort staat op 256, de poort op 268 en de stand op 344. De maat die macOS krijgt is die van `info`.
- **Volgorde van de poort** (`poorten.rs`, `luistert`): de poort staat er in de volgorde van het netwerk, dus big-endian.
- **Commando en omgeving** (`poorten.rs`, `argumenten`): `sysctl` schrijft zonder buffer alleen de maat, en daarna hoogstens `maat` bytes in `buffer`.
- **Vorm van `KERN_PROCARGS2`** (`poorten.rs`, `ontleed`): het aantal argumenten, het pad van het programma, de argumenten en de variabelen, elk met een nul erachter.

## Gevolgen

- Stop een proces nooit op alleen een pid; gebruik `Proces`.
- Geef `pidinfo` nooit een struct met pointers of met waarden waarvoor nul niet geldig is.
- De test `gelijk_aan_ps_en_lsof` bewaakt de vaste plekken; draai hem op een nieuwe versie van macOS.
