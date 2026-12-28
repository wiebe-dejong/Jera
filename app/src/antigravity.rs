pub fn naam(titel: &str) -> Option<&str> {
    titel.split_once(' ').map(|(_, naam)| naam.trim()).filter(|naam| !naam.is_empty())
}

pub fn gesprek(titel: &str) -> Option<&str> {
    titel.split(' ').next().filter(|id| id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'))
}

pub fn bestaat(id: &str) -> bool {
    crate::thuis().join(".gemini/antigravity-cli/conversations").join(format!("{id}.db")).is_file()
}

#[cfg(test)]
mod tests {
    #[test]
    fn titels() {
        let titels = [
            ("", None, None),
            (" ", None, None),
            (
                "38348bb4-bd16-4824-be5e-1bc4810f2549 Dutch Instruction Confirmation",
                Some("38348bb4-bd16-4824-be5e-1bc4810f2549"),
                Some("Dutch Instruction Confirmation"),
            ),
            ("511dc4f9-ea7b-4e13-9e5a-fe8989d751cc ", Some("511dc4f9-ea7b-4e13-9e5a-fe8989d751cc"), None),
        ];
        for (titel, id, naam) in titels {
            assert_eq!((super::gesprek(titel), super::naam(titel)), (id, naam), "{titel}");
        }
    }
}
