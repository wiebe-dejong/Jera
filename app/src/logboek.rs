//! Het logboek: `logboek/jera.log` in de gegevensmap, alleen op deze Mac. Er staat in wat er misging,
//! nooit wat er in een terminal staat, de inhoud van een bestand, een titel of een prompt.

use std::{
    io::{Read, Seek, SeekFrom, Write},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use crate::opslag;

/// Groter wordt het logboek niet: dan begint een nieuw, en het vorige blijft staan.
const MAX: u64 = 1 << 20;
/// Langer dan dit wordt een regel niet.
const MAX_REGEL: usize = 2000;
/// Dezelfde fout komt binnen deze tijd niet nog een keer in het logboek: wat Jera steeds opnieuw
/// leest, zou het anders vullen.
const HERHAAL: Duration = Duration::from_secs(600);

pub fn map() -> PathBuf {
    crate::gegevens().join("logboek")
}

pub fn bestand() -> PathBuf {
    map().join("jera.log")
}

/// Zet een regel in het logboek: de tijd, het onderdeel en wat er misging. Mislukt nooit hoorbaar.
pub fn noteer(onderdeel: &str, tekst: &str) {
    let tekst: String = schoon(tekst).chars().take(MAX_REGEL).collect();
    let regel = format!("{} {onderdeel}: {}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), tekst.trim().replace('\n', " / "));
    if cfg!(debug_assertions) {
        eprint!("{regel}");
    }
    // Een test schrijft niet in de gegevensmap.
    if cfg!(test) {
        return;
    }
    static LAATST: Mutex<Vec<(String, Instant)>> = Mutex::new(Vec::new());
    let mut laatst = opslag::slot(&LAATST);
    laatst.retain(|(_, wanneer)| wanneer.elapsed() < HERHAAL);
    let kenmerk = format!("{onderdeel}: {tekst}");
    if laatst.iter().any(|(eerder, _)| *eerder == kenmerk) {
        return;
    }
    laatst.push((kenmerk, Instant::now()));
    // Tot hier vast: twee regels tegelijk schrijven of wisselen van bestand gaat zo ook goed.
    let pad = bestand();
    if std::fs::metadata(&pad).is_ok_and(|m| m.len() > MAX) {
        let _ = std::fs::rename(&pad, vorige());
    }
    if let Ok(mut bestand) = open_eigen(&pad, true) {
        let _ = bestand.write_all(regel.as_bytes());
    }
}

/// Het logboek van voor het huidige, zie `MAX`.
fn vorige() -> PathBuf {
    map().join("jera.1.log")
}

/// Opent een bestand dat alleen ik mag lezen, met zijn map: erachter schrijven, of leeg beginnen.
pub fn open_eigen(pad: &Path, erachter: bool) -> std::io::Result<std::fs::File> {
    if let Some(map) = pad.parent() {
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(map)?;
    }
    let bestand = std::fs::OpenOptions::new().create(true).write(true).append(erachter).truncate(!erachter).mode(0o600).open(pad)?;
    // Een bestand van een eerdere versie kan nog ruimere rechten hebben.
    bestand.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(bestand)
}

/// De laatste `aantal` regels.
pub fn staart(aantal: usize) -> String {
    let mut tekst = String::new();
    for pad in [vorige(), bestand()] {
        let Ok(mut bestand) = std::fs::File::open(pad) else { continue };
        let lang = bestand.metadata().map(|m| m.len()).unwrap_or(0);
        let mut bytes = Vec::new();
        let vanaf = lang.saturating_sub((aantal * MAX_REGEL) as u64);
        if bestand.seek(SeekFrom::Start(vanaf)).is_ok() && bestand.read_to_end(&mut bytes).is_ok() {
            tekst.push_str(&String::from_utf8_lossy(&bytes));
        }
    }
    let regels: Vec<&str> = tekst.lines().collect();
    regels[regels.len().saturating_sub(aantal)..].join("\n")
}

/// Maakt het logboek leeg.
pub fn wis() -> std::io::Result<()> {
    match std::fs::remove_file(vorige()) {
        Err(fout) if fout.kind() != std::io::ErrorKind::NotFound => return Err(fout),
        _ => {}
    }
    open_eigen(&bestand(), false).map(drop)
}

/// Haalt weg wat niet in een logboek hoort: de thuismap wordt `~`, en een wachtwoord in een link, een
/// token, een privésleutel en de waarde achter een naam als `api_key` worden `***`.
pub fn schoon(tekst: &str) -> String {
    /// Na elkaar, want een geheim kan in de waarde van een andere naam staan. Eerst wat zelf zegt waar
    /// het ophoudt; wat tot de volgende spatie gaat, slokt anders alleen het begin op.
    static RONDES: OnceLock<Result<[regex::Regex; 3], regex::Error>> = OnceLock::new();
    let thuis = crate::thuis().display().to_string();
    let tekst = if thuis.len() > 1 { tekst.replace(&thuis, "~") } else { tekst.to_string() };
    let rondes = RONDES.get_or_init(|| {
        let sleutel = r"(?s:-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----.*?(?:-----END [A-Z ]*PRIVATE KEY(?: BLOCK)?-----|\z))";
        let tussen_tekens = concat!(
            // De naam, in TypeScript ook met een type erachter, en dan de waarde tot het sluitende teken.
            r#"(?i:(?P<a>[\w-]*(?:authorization|token|password|passwd|secret|api[_-]?key|private[_-]?key)[\w-]*\\?["'`]?\s*(?::\s*\w+\s*)?(?:[:!]?={1,3}>?|:)\s*))"#,
            r#"(?:\\"(?:[^"\\]|\\[^"])*(?:\\"|\z)|"(?:\\.|[^"\\\n])+"?|'(?:\\.|[^'\\\n])+'?|`(?:\\.|[^`\\])+`?)"#,
        );
        let los = concat!(
            r"(?P<a>[a-zA-Z][a-zA-Z0-9+.-]*://)[^/\s@]+@",
            r"|\b(?:gh[pousr]_|github_pat_|glpat-|sk-|[sr]k_(?:live|test)_|rnd_|xox[a-z]-|AKIA|AIza|eyJ)[A-Za-z0-9_.\-]{8,}",
            // Zonder aanhalingstekens tot de volgende spatie.
            r#"|(?i:(?P<b>[\w-]*(?:authorization|token|password|passwd|secret|api[_-]?key|private[_-]?key)(?:[_-][\w-]*)?["']?\s*(?::?={1,3}>?|:)\s*)(?:(?:bearer|basic|token)\s+)?[^\s"',]+)"#,
        );
        Ok([regex::Regex::new(sleutel)?, regex::Regex::new(tussen_tekens)?, regex::Regex::new(los)?])
    });
    match rondes {
        // Een groep die een ronde niet heeft, is leeg.
        Ok(rondes) => rondes.iter().fold(tekst, |tekst, ronde| ronde.replace_all(&tekst, "$a$b***").into_owned()),
        // Liever niets dan een geheim.
        Err(_) => "***".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zonder_geheimen() {
        let thuis = crate::thuis();
        let zinnen = [
            (format!("fatal: {}/x bestaat niet", thuis.display()), "fatal: ~/x bestaat niet"),
            ("kan https://jan:geheim@github.com/a/b.git niet lezen".into(), "kan https://***github.com/a/b.git niet lezen"),
            ("met ghp_abcdefghijklmnop1234 erin".into(), "met *** erin"),
            ("Authorization: Bearer abc.def".into(), "Authorization: ***"),
            ("token=abc123 rest".into(), "token=*** rest"),
            ("GITHUB_TOKEN=abc123 rest".into(), "GITHUB_TOKEN=*** rest"),
            ("DB_PASSWORD=abc123def".into(), "DB_PASSWORD=***"),
            ("AWS_SECRET_ACCESS_KEY: abc123def".into(), "AWS_SECRET_ACCESS_KEY: ***"),
            ("van https://example.com/a?access_token=abc123 af".into(), "van https://example.com/a?access_token=*** af"),
            ("Authorization: token abcdef12".into(), "Authorization: ***"),
            ("stripe sk_live_abcdef12345 en AIzaabcdef12345".into(), "stripe *** en ***"),
            ("api_key: \"abc met een \\\" erin\", poort 1".into(), "api_key: ***, poort 1"),
            ("const apiKey: string = 'abc';".into(), "const apiKey: *** = ***;"),
            ("secret => `abc`".into(), "secret => ***"),
            ("privateKey: \"abc".into(), "privateKey: ***"),
            (r#"{\"password\": \"abc\", \"a\": 1}"#.into(), r#"{\"password\": ***, \"a\": 1}"#),
            ("a\n-----BEGIN RSA PRIVATE KEY-----\nabc\n-----END RSA PRIVATE KEY-----\nb".into(), "a\n***\nb"),
            ("-----BEGIN PRIVATE KEY-----\nabc".into(), "***"),
            ("-----BEGIN PGP PRIVATE KEY BLOCK-----\nabc\n-----END PGP PRIVATE KEY BLOCK-----\nb".into(), "***\nb"),
            ("naam: \"blijft\", password = \"\"".into(), "naam: \"blijft\", password = \"\""),
            ("could not read Password for 'https://github.com': prompts disabled".into(), "could not read Password for 'https://github.com': prompts disabled"),
            ("te veel tokens: 12".into(), "te veel tokens: 12"),
            ("gewone fout: exit 128".into(), "gewone fout: exit 128"),
        ];
        for (zin, verwacht) in zinnen {
            assert_eq!(schoon(&zin), verwacht);
        }
    }

    #[test]
    fn zonder_sleutels_uit_code() {
        for tekst in [
            "+const apiKey = \"GEHEIM-1\";",
            "+const apiKey: string = 'GEHEIM-1';",
            "+  \"password\": \"GEHEIM met een \\\" erin\",",
            "+  secret => `GEHEIM`",
            "+if password == \"GEHEIM\" || token := 'GEHEIM'",
            "+  privateKey: \"GEHEIM",
            "+stripe(\"sk_live_GEHEIM12345\")",
            "+maps(\"AIzaGEHEIM12345\")",
            "+-----BEGIN RSA PRIVATE KEY-----\n+GEHEIM\n+GEHEIM\n+-----END RSA PRIVATE KEY-----",
            "+-----BEGIN PRIVATE KEY-----\n+GEHEIM",
            "+private_key: -----BEGIN RSA PRIVATE KEY-----\n+GEHEIM",
            "+export PRIVATE_KEY=-----BEGIN PRIVATE KEY-----\n+GEHEIM\n+-----END PRIVATE KEY-----",
            "+PRIVATE_KEY=\"-----BEGIN PRIVATE KEY-----\n+GEHEIM\n+-----END PRIVATE KEY-----\"",
            "+PRIVATE_KEY='-----BEGIN PRIVATE KEY-----\n+GEHEIM",
            "+auth_token=SecretStr(secret_value=\"GEHEIM\")",
            "+password=make_password(password=\"GEHEIM\")",
            "+Authorization: Token token=\"GEHEIM\"",
        ] {
            assert!(!schoon(tekst).contains("GEHEIM"), "{tekst}: {}", schoon(tekst));
        }
        assert_eq!(schoon("+ token: \"x1\",\n+ naam: \"blijft\""), "+ token: ***,\n+ naam: \"blijft\"");
    }
}
