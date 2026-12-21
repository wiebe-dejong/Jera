//! Wat Jera van een OpenCode-sessie ziet: de titel die OpenCode op zijn terminal zet.
//! De stand meldt OpenCode zelf met OSC 7501. De meting staat in `research/opencode.md`.

/// Staat voor de naam van de sessie. Zonder naam is de titel `OpenCode`.
const VOOR: &str = "OC | ";

/// De naam die OpenCode de sessie gaf. Langer dan 40 tekens is hij afgekapt met `…`.
pub fn naam(titel: &str) -> Option<&str> {
    titel.strip_prefix(VOOR).filter(|naam| !naam.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De titels van de proefsessie met OpenCode 2.6.6, in de volgorde waarin ze kwamen.
    #[test]
    fn titels() {
        let titels = [
            // Het beginscherm, en de eerste seconden van een sessie, tot OpenCode de naam bedacht.
            ("OpenCode", None),
            ("OC | Run sleep 20 command", Some("Run sleep 20 command")),
            // Na het afsluiten.
            ("", None),
            // Niet gemeten: boven 40 tekens kapt OpenCode de naam af (`app.tsx`).
            ("OC | Een heel lange naam die OpenCode afk…", Some("Een heel lange naam die OpenCode afk…")),
        ];
        for (titel, verwacht) in titels {
            assert_eq!(naam(titel), verwacht, "{titel}");
        }
    }
}
