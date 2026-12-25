//! Wat Jera van een Codex-sessie ziet: de titel die Codex op zijn terminal zet.
//! De meting staat in `research/codex-antigravity.md`.

use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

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

/// Het begin van het id van het gesprek, achteraan in de titel. Codex kapt het af: `… | 01a2a8cf-…...`.
/// Een id is een UUID met een tijd voorop, dus dit begin heeft er maar één.
pub fn draad(titel: &str) -> Option<&str> {
    let id = titel.rsplit(" | ").next()?.strip_suffix("...")?;
    (id.len() > 20 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')).then_some(id)
}

/// Het hele id van het gesprek dat met `begin` begint. Leeg zolang er niets in getypt is: dan heeft het
/// nog geen bestand. Van een subagent is het dat van de sessie waar hij bij hoort.
pub fn gesprek(begin: &str) -> Option<String> {
    gesprek_in(&crate::thuis().join(".codex/sessions"), begin)
}

/// Het bestand van het gesprek waarvan het id zo begint.
pub fn pad_in(map: &Path, begin: &str) -> Option<PathBuf> {
    let mappen = |map: PathBuf| std::fs::read_dir(map).into_iter().flatten().flatten().map(|deel| deel.path());
    let dit = |pad: &PathBuf| {
        let naam = pad.file_name().unwrap_or_default().to_string_lossy();
        naam.strip_prefix("rollout-").and_then(|rest| rest.get(20..)).is_some_and(|id| id.starts_with(begin))
    };
    // Jaar, maand, dag, en daarin `rollout-2026-12-24T17-08-28-<id>.jsonl`.
    match dagen(begin) {
        Some(dagen) => dagen.into_iter().flat_map(|dag| mappen(map.join(dag))).find(dit),
        None => mappen(map.to_path_buf()).flat_map(mappen).flat_map(mappen).flat_map(mappen).find(dit),
    }
}

/// De mappen waarin het gesprek kan staan: een id van versie 7 begint met de tijd waarop het begon.
/// De dagen ernaast tellen mee, voor een Mac die intussen in een andere tijdzone staat.
fn dagen(id: &str) -> Option<[String; 3]> {
    let (tijd, versie) = (format!("{}{}", id.get(..8)?, id.get(9..13)?), id.get(14..15)?);
    let tijd = i64::from_str_radix(&tijd, 16).ok().filter(|_| versie == "7")?;
    let dag = chrono::DateTime::from_timestamp_millis(tijd)?.with_timezone(&chrono::Local);
    Some([0, -1, 1].map(|naast| (dag + chrono::TimeDelta::days(naast)).format("%Y/%m/%d").to_string()))
}

fn gesprek_in(map: &Path, begin: &str) -> Option<String> {
    let mut kop = String::new();
    BufReader::new(File::open(pad_in(map, begin)?).ok()?).read_line(&mut kop).ok()?;
    let kop: serde_json::Value = serde_json::from_str(&kop).ok()?;
    let kop = &kop["payload"];
    let id = if kop["source"]["subagent"].is_null() { &kop["id"] } else { &kop["session_id"] };
    id.as_str().map(String::from)
}

/// De naam die Codex de sessie gaf: wat in de titel tussen de stand en de map staat.
pub fn naam(titel: &str) -> Option<&str> {
    let titel = match draad(titel) {
        Some(_) => titel.rsplit_once(" | ")?.0,
        None => titel,
    };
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
            assert_eq!(draad(titel), None, "{titel}");
            // Met het id erachter, zoals Jera Codex start.
            let met_id = format!("{titel} | 01a2a8cf-9da8-78d3-ba9e-10ca8...");
            assert_eq!(super::naam(&met_id), naam, "{met_id}");
            assert_eq!(draad(&met_id), Some("01a2a8cf-9da8-78d3-ba9e-10ca8"), "{met_id}");
        }
    }

    #[test]
    fn gesprek_bij_het_begin() {
        let map = std::env::temp_dir().join(format!("jera-codex-{}", std::process::id()));
        let dag = map.join(&dagen("01a2a8cc-3238-7301").unwrap()[0]);
        std::fs::create_dir_all(&dag).unwrap();
        assert_eq!(dagen("01a2a8cc-3238-4301-af39-d4729fd47e44"), None);
        let (hoofd, sub) = ("01a2a8cc-3238-7301-af39-d4729fd47e44", "01a2a8cc-7d38-7102-97b4-5eee28bc7df9");
        for (id, source) in [(hoofd, serde_json::json!("cli")), (sub, serde_json::json!({ "subagent": { "thread_spawn": {} } }))] {
            let kop = serde_json::json!({ "type": "session_meta", "payload": { "id": id, "session_id": hoofd, "source": source } });
            std::fs::write(dag.join(format!("rollout-2026-12-24T17-04-44-{id}.jsonl")), format!("{kop}\n{{}}\n")).unwrap();
        }
        for (begin, verwacht) in [(&hoofd[..29], Some(hoofd)), (hoofd, Some(hoofd)), (&sub[..29], Some(hoofd)), ("01a2a8d0-539a-78e0-a024-fb925", None)] {
            assert_eq!(gesprek_in(&map, begin).as_deref(), verwacht, "{begin}");
        }
        std::fs::remove_dir_all(map).unwrap();
    }
}
