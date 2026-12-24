//! Wat Jera onthoudt voor na een herstart: de tabs met hun sessies, in `sessies.json` in de
//! gegevensmap. Hoe een sessie haar gesprek terugkrijgt staat in `commando` van `Soort`.

use std::{
    io,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::venster::Soort;

/// De tabs, en op welke plek de actieve staat.
#[derive(Clone, PartialEq, Default, Debug)]
pub struct Bewaard {
    pub actief: usize,
    pub tabs: Vec<Tab>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Tab {
    pub root: PathBuf,
    pub gekozen: usize,
    pub sessies: Vec<Sessie>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct Sessie {
    pub map: PathBuf,
    pub soort: Soort,
    /// Het id van haar gesprek. Leeg zolang ze er geen heeft.
    pub gesprek: Option<String>,
    /// De naam die ik haar gaf.
    pub naam: Option<String>,
}

/// Hoe een soort in het bestand heet.
const SOORTEN: [(&str, Soort); 5] = [
    ("claude", Soort::Claude),
    ("terminal", Soort::Terminal),
    ("codex", Soort::Codex),
    ("antigravity", Soort::Antigravity),
    ("gebo", Soort::Gebo),
];

pub fn bestand() -> PathBuf {
    crate::gegevens().join("sessies.json")
}

pub fn bewaar(pad: &Path, bewaard: &Bewaard) -> io::Result<()> {
    let tabs: Vec<Value> = bewaard
        .tabs
        .iter()
        .map(|tab| {
            let sessies: Vec<Value> = tab
                .sessies
                .iter()
                .map(|s| {
                    let soort = SOORTEN.iter().find(|(_, soort)| *soort == s.soort).map(|(woord, _)| *woord);
                    json!({ "map": s.map, "soort": soort, "gesprek": s.gesprek, "naam": s.naam })
                })
                .collect();
            json!({ "root": tab.root, "gekozen": tab.gekozen, "sessies": sessies })
        })
        .collect();
    // Eerst ernaast: een half bestand zou alle sessies kwijt zijn.
    let nieuw = pad.with_extension("nieuw");
    if let Some(map) = pad.parent() {
        std::fs::create_dir_all(map)?;
    }
    std::fs::write(&nieuw, json!({ "actief": bewaard.actief, "tabs": tabs }).to_string())?;
    std::fs::rename(&nieuw, pad)
}

/// Leest de tabs terug. Een map die er niet meer is, valt weg, en ook een sessie die niet te lezen
/// is. Zonder bestand, of met een kapot bestand, is er niets.
pub fn lees(pad: &Path) -> Bewaard {
    let json: Value = std::fs::read_to_string(pad).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    let (tabs, actief) = over(&json["tabs"], &json["actief"], |tab| {
        let root = map(&tab["root"])?;
        let (sessies, gekozen) = over(&tab["sessies"], &tab["gekozen"], |s| {
            let tekst = |sleutel: &str| s[sleutel].as_str().map(String::from);
            let soort = SOORTEN.iter().find(|(woord, _)| s["soort"] == **woord)?.1;
            // Het id gaat mee in een commando voor de shell.
            let gesprek = tekst("gesprek").filter(|id| is_id(id));
            Some(Sessie { map: map(&s["map"])?, soort, gesprek, naam: tekst("naam") })
        });
        Some(Tab { root, gekozen, sessies })
    });
    Bewaard { actief, tabs }
}

/// Wat er van een lijst te lezen is, en waar het gekozen onderdeel daarin nu staat.
fn over<T>(lijst: &Value, gekozen: &Value, lees: impl Fn(&Value) -> Option<T>) -> (Vec<T>, usize) {
    let gekozen = gekozen.as_u64().unwrap_or_default() as usize;
    let mut plek = 0;
    let mut uit = Vec::new();
    for (index, deel) in lijst.as_array().into_iter().flatten().enumerate() {
        let Some(deel) = lees(deel) else { continue };
        if index <= gekozen {
            plek = uit.len();
        }
        uit.push(deel);
    }
    (uit, plek)
}

fn map(json: &Value) -> Option<PathBuf> {
    json.as_str().map(PathBuf::from).filter(|map| map.is_dir())
}

/// Of dit het id van een gesprek kan zijn: alleen tekens die in de shell niets betekenen.
fn is_id(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric()) && id.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Een lege map voor deze test, met daarin de mappen `a` en `b`.
    fn proefmap(naam: &str) -> PathBuf {
        let map = std::env::temp_dir().join(format!("jera-herstart-{naam}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&map);
        for deel in ["a", "b"] {
            std::fs::create_dir_all(map.join(deel)).unwrap();
        }
        map
    }

    fn sessie(map: PathBuf, soort: Soort, gesprek: Option<&str>) -> Sessie {
        Sessie { map, soort, gesprek: gesprek.map(String::from), naam: None }
    }

    #[test]
    fn elke_soort_komt_terug() {
        let map = proefmap("soorten");
        let mut sessies: Vec<Sessie> = Soort::ALLE.into_iter().map(|soort| sessie(map.join("a"), soort, Some("ses_1-a"))).collect();
        sessies[0].naam = Some("mijn \"naam\"".into());
        sessies[1].gesprek = None;
        let bewaard = Bewaard {
            actief: 1,
            tabs: vec![
                Tab { root: map.join("b"), gekozen: 0, sessies: vec![] },
                Tab { root: map.join("a"), gekozen: 3, sessies },
            ],
        };
        // De gegevensmap bestaat de eerste keer nog niet.
        let pad = map.join("gegevens/sessies.json");
        bewaar(&pad, &bewaard).unwrap();
        bewaar(&pad, &bewaard).unwrap();
        assert_eq!(lees(&pad), bewaard);
        assert!(!pad.with_extension("nieuw").exists());
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn verdwenen_map() {
        let map = proefmap("weg");
        let (a, b, weg) = (map.join("a"), map.join("b"), map.join("weg"));
        let pad = map.join("sessies.json");
        let claude = |map: &PathBuf| sessie(map.clone(), Soort::Claude, None);
        let tabs = vec![
            Tab { root: weg.clone(), gekozen: 0, sessies: vec![claude(&weg)] },
            // De gekozen sessie blijft gekozen als er een voor haar wegvalt.
            Tab { root: a.clone(), gekozen: 2, sessies: vec![claude(&a), claude(&weg), claude(&b)] },
            Tab { root: b.clone(), gekozen: 0, sessies: vec![claude(&weg)] },
        ];
        bewaar(&pad, &Bewaard { actief: 1, tabs }).unwrap();
        let verwacht = vec![
            Tab { root: a.clone(), gekozen: 1, sessies: vec![claude(&a), claude(&b)] },
            Tab { root: b, gekozen: 0, sessies: vec![] },
        ];
        assert_eq!(lees(&pad), Bewaard { actief: 0, tabs: verwacht });
        std::fs::remove_dir_all(map).unwrap();
    }

    #[test]
    fn kapot_bestand() {
        let map = proefmap("kapot");
        let pad = map.join("sessies.json");
        assert_eq!(lees(&pad), Bewaard::default());
        for tekst in ["", "{\"tabs\":[{", "[]", "null", "{\"actief\":\"x\",\"tabs\":3}", "{\"tabs\":[null,{\"root\":4}]}"] {
            std::fs::write(&pad, tekst).unwrap();
            assert_eq!(lees(&pad), Bewaard::default(), "{tekst}");
        }
        // Wat wel te lezen is, blijft. Een id dat de shell iets zou laten doen, telt niet.
        let a = map.join("a");
        let regel = |soort: &str, id: &str| json!({ "map": a, "soort": soort, "gesprek": id });
        let sessies = [regel("onbekend", "x"), regel("claude", "x; rm -rf /"), regel("claude", "--last"), regel("codex", "01a2")];
        std::fs::write(&pad, json!({ "actief": 9, "tabs": [{ "root": a, "sessies": sessies }] }).to_string()).unwrap();
        let lijst = vec![
            sessie(a.clone(), Soort::Claude, None),
            sessie(a.clone(), Soort::Claude, None),
            sessie(a.clone(), Soort::Codex, Some("01a2")),
        ];
        assert_eq!(lees(&pad), Bewaard { actief: 0, tabs: vec![Tab { root: a, gekozen: 0, sessies: lijst }] });
        std::fs::remove_dir_all(map).unwrap();
    }
}
