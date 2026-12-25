//! Wat Jera van een Gebo-sessie ziet: de titel die Gebo op zijn terminal zet. Gebo is een fork
//! van OpenCode (https://github.com/wiebe-dejong/gebo). De stand meldt Gebo zelf met OSC 7501. De meting staat in `research/opencode.md`.

/// Staat voor de naam van de sessie. Zonder naam is de titel `Gebo`.
const VOOR: &str = "Gebo | ";

/// De naam die Gebo de sessie gaf. Langer dan 40 tekens is hij afgekapt met `…`.
pub fn naam(titel: &str) -> Option<&str> {
    titel.strip_prefix(VOOR).filter(|naam| !naam.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// De titels van een proefsessie met Gebo (OpenCode 2.6.6), in de volgorde waarin ze kwamen.
    #[test]
    fn titels() {
        let titels = [
            // Het beginscherm, en de eerste seconden van een sessie, tot Gebo de naam bedacht.
            ("Gebo", None),
            ("Gebo | Python optellen functie", Some("Python optellen functie")),
            // Na het afsluiten.
            ("", None),
            // Niet gemeten: boven 40 tekens kapt Gebo de naam af (`app.tsx`).
            ("Gebo | Een heel lange naam die Gebo afk…", Some("Een heel lange naam die Gebo afk…")),
        ];
        for (titel, verwacht) in titels {
            assert_eq!(naam(titel), verwacht, "{titel}");
        }
    }
}
