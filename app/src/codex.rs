//! Wat Jera van een Codex-sessie ziet: de titel die Codex op zijn terminal zet.
//! De meting staat in `research/codex-antigravity.md`.

use crate::status::Gelezen;

/// Staat vooraan in de titel zolang Codex op mij wacht. Het uitroepteken wisselt met een punt.
const WACHT: [&str; 2] = ["[ ! ] Action Required", "[ . ] Action Required"];

/// Het teken dat vooraan draait zolang Codex werkt, is een braille-teken.
fn draait(c: char) -> bool {
    ('\u{2800}'..='\u{28FF}').contains(&c)
}

/// De stand uit de titel. Zonder titel staat Codex nog op een scherm bij de start.
/// Een vraag en een verzoek om toestemming hebben dezelfde titel.
pub fn stand(titel: &str) -> Option<Gelezen> {
    match titel.chars().next()? {
        _ if WACHT.iter().any(|wacht| titel.starts_with(wacht)) => Some(Gelezen::Toestemming),
        c if draait(c) => Some(Gelezen::Bezig),
        _ => Some(Gelezen::Klaar),
    }
}

/// De naam die Codex de sessie gaf: wat in de titel tussen de stand en de map staat.
pub fn naam(titel: &str) -> Option<&str> {
    let mut rest = titel.trim_start_matches(|c| draait(c) || c == ' ');
    if let Some(na) = WACHT.iter().find_map(|wacht| rest.strip_prefix(wacht)) {
        rest = na.trim_start_matches(" | ");
    }
    let (naam, _map) = rest.rsplit_once(" | ")?;
    // Zolang Codex de naam bedenkt, staat er `renaming...`.
    (!naam.starts_with("renaming...")).then_some(naam)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De titels van de proefsessie, in de volgorde waarin ze kwamen.
    #[test]
    fn titels_van_de_proef() {
        let proef = [
            ("", None, None),
            ("proef", Some(Gelezen::Klaar), None),
            ("⠙ proef", Some(Gelezen::Bezig), None),
            ("⠙ renaming... ⠙ | proef", Some(Gelezen::Bezig), None),
            // 0.172.0 toont het begin van de opdracht tot de naam er is.
            ("⠼ Maak met touch het lege bestand /Users/wiebed... | proef", Some(Gelezen::Bezig), Some("Maak met touch het lege bestand /Users/wiebed...")),
            ("⠹ Voer shell-commando uit | proef", Some(Gelezen::Bezig), Some("Voer shell-commando uit")),
            ("Voer shell-commando uit | proef", Some(Gelezen::Klaar), Some("Voer shell-commando uit")),
            ("[ ! ] Action Required | Voer shell-commando uit | proef", Some(Gelezen::Toestemming), Some("Voer shell-commando uit")),
            ("[ . ] Action Required | Voer shell-commando uit | proef", Some(Gelezen::Toestemming), Some("Voer shell-commando uit")),
            ("[ ! ] Action Required | proef", Some(Gelezen::Toestemming), None),
        ];
        for (titel, stand, naam) in proef {
            assert_eq!(super::stand(titel), stand, "{titel}");
            assert_eq!(super::naam(titel), naam, "{titel}");
        }
    }
}
