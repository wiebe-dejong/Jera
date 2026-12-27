const VOOR: &str = "Gebo | ";

pub fn naam(titel: &str) -> Option<&str> {
    titel.strip_prefix(VOOR).filter(|naam| !naam.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titels() {
        let titels = [
            ("Gebo", None),
            ("Gebo | Python optellen functie", Some("Python optellen functie")),
            ("", None),
            ("Gebo | Een heel lange naam die Gebo afk…", Some("Een heel lange naam die Gebo afk…")),
        ];
        for (titel, verwacht) in titels {
            assert_eq!(naam(titel), verwacht, "{titel}");
        }
    }
}
