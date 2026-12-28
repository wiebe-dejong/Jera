use std::path::{Path, PathBuf};

const VOOR: &str = "Gebo | ";

pub fn naam(titel: &str) -> Option<&str> {
    titel.strip_prefix(VOOR).filter(|naam| !naam.is_empty())
}

pub fn database() -> PathBuf {
    crate::thuis().join(".local/share/opencode/opencode-fork.db")
}

pub fn werkte_lokaal(db: &Path, map: &Path) -> bool {
    let vraag = "select distinct directory from session_v2 where json_valid(metadata) and json_extract(metadata, '$.\"gebo.network\"') is not null";
    let Some(rijen) = crate::artifacts::lees_rijen(db, vraag) else { return true };
    let echt = |pad: &Path| pad.canonicalize().unwrap_or_else(|_| pad.to_path_buf());
    let map = echt(map);
    rijen.iter().filter_map(|rij| rij["directory"].as_str()).map(|pad| echt(Path::new(pad))).any(|pad| pad.starts_with(&map) || map.starts_with(&pad))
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

    #[test]
    fn een_lokale_sessie_telt_voor_haar_map() {
        let basis = std::env::temp_dir().join(format!("jera-gebo-lokaal-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&basis);
        for map in ["uit/src", "weer-aan", "gewoon", "uit-ander"] {
            std::fs::create_dir_all(basis.join(map)).unwrap();
        }
        let db = basis.join("gebo.db");
        assert!(!werkte_lokaal(&db, &basis.join("uit")), "zonder Gebo");
        let sql = |tekst: &str| assert!(std::process::Command::new("/usr/bin/sqlite3").arg(&db).arg(tekst).status().unwrap().success());
        sql("create table session_v2 (directory text, metadata text)");
        for (map, metadata) in [("uit/src", r#"'{"gebo.network":"off"}'"#), ("weer-aan", r#"'{"gebo.network":"on"}'"#), ("gewoon", "null"), ("gewoon", "'{}'")] {
            sql(&format!("insert into session_v2 values ('{}', {metadata})", basis.join(map).display()));
        }
        for (map, lokaal) in [("uit", true), ("uit/src", true), ("weer-aan", true), ("gewoon", false), ("uit-ander", false)] {
            assert_eq!(werkte_lokaal(&db, &basis.join(map)), lokaal, "{map}");
        }
        sql("drop table session_v2");
        assert!(werkte_lokaal(&db, &basis.join("gewoon")), "onleesbaar");
        let _ = std::fs::remove_dir_all(&basis);
    }
}
