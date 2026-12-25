//! Het voorstel van Claude voor een commitbericht (`claude -p`). Alleen de bestanden met een vinkje gaan mee, en
//! nooit de inhoud van een bestand dat op een geheim lijkt.

use std::{
    path::Path,
    sync::{OnceLock, atomic::AtomicBool},
    time::Duration,
};

use super::draai::{self, Fout, LEZEN, Loop, Soort, lees as git};
use super::Wijziging;
use crate::{logboek, programma};

/// Zoveel van de diff gaat hooguit mee.
const MEEST: usize = 40_000;
/// Zoveel bestandsnamen gaan hooguit mee.
const MEEST_NAMEN: usize = 200;
const WACHT: Duration = Duration::from_secs(60);

/// Of een bestand op een geheim lijkt: dan gaat alleen zijn naam mee. Liever een te veel dan een te weinig.
pub fn geheim(pad: &str) -> bool {
    let pad = pad.to_lowercase();
    let naam = pad.rsplit('/').next().unwrap_or(&pad);
    const EINDE: [&str; 15] = [
        ".pem", ".key", ".p12", ".pfx", ".p8", ".ppk", ".jks", ".keystore", ".kdbx", ".tfstate", ".tfvars", ".asc", ".gpg", ".ovpn", ".keychain-db",
    ];
    const NAAM: [&str; 10] = [".netrc", "_netrc", ".npmrc", ".pypirc", ".htpasswd", ".pgpass", ".git-credentials", ".dockercfg", "kubeconfig", "auth.json"];
    const DEEL: [&str; 9] = ["secret", "credential", "password", "passwd", "id_rsa", "id_dsa", "id_ecdsa", "id_ed25519", "service-account"];
    const MAP: [&str; 4] = [".ssh", ".aws", ".gnupg", ".kube"];
    naam.starts_with(".env")
        || naam.ends_with(".env")
        || naam.contains(".env.")
        || EINDE.iter().any(|e| naam.ends_with(e))
        || NAAM.contains(&naam)
        || DEEL.iter().any(|d| naam.contains(d))
        || pad.split('/').rev().skip(1).any(|m| MAP.contains(&m) || m == "secrets" || m == "credentials")
}

/// Vervangt wat in code een geheim is en `logboek::schoon` niet ziet: een waarde tussen aanhalingstekens, de sleutels van
/// Stripe en Google, en een privésleutel als blok.
fn zonder_sleutels(tekst: &str) -> String {
    static SLEUTEL: OnceLock<Result<regex::Regex, regex::Error>> = OnceLock::new();
    let sleutel = SLEUTEL.get_or_init(|| {
        regex::Regex::new(concat!(
            r"(?s:-----BEGIN [A-Z ]*PRIVATE KEY-----.*?(?:-----END [A-Z ]*PRIVATE KEY-----|\z))",
            r"|\b(?:[sr]k_(?:live|test)_|AIza)[A-Za-z0-9_\-]{8,}",
            // de naam, in TypeScript ook met een type erachter, en dan de waarde tot het sluitende teken
            r#"|(?i:(?P<naam>[\w-]*(?:authorization|token|password|passwd|secret|api[_-]?key|private[_-]?key)[\w-]*["'`]?\s*(?::\s*\w+\s*)?(?:[:!]?={1,3}>?|:)\s*))"#,
            r#"(?:"(?:\\.|[^"\\\n])+"?|'(?:\\.|[^'\\\n])+'?|`(?:\\.|[^`\\])+`?)"#,
        ))
    });
    match sleutel {
        Ok(sleutel) => sleutel.replace_all(tekst, "$naam***").into_owned(),
        // dan liever geen diff
        Err(_) => String::new(),
    }
}

/// Wat Claude te lezen krijgt.
fn vraag(map: &Path, gekozen: &[Wijziging]) -> String {
    let mut wat: String = gekozen.iter().take(MEEST_NAMEN).map(|w| format!("{} {}\n", w.soort, w.pad)).collect();
    if gekozen.len() > MEEST_NAMEN {
        wat += &format!("and {} more files\n", gekozen.len() - MEEST_NAMEN);
    }
    let open = |w: &&Wijziging| !w.nieuw && !geheim(&w.pad) && !w.oud.as_deref().is_some_and(geheim);
    let paden: Vec<&str> = gekozen.iter().filter(open).flat_map(|w| [Some(w.pad.as_str()), w.oud.as_deref()]).flatten().take(MEEST_NAMEN * 5).collect();
    let diff = |soort: &[&str]| {
        // geen textconv: dat kan een versleuteld bestand leesbaar maken
        let vast = ["--literal-pathspecs", "diff", "--no-ext-diff", "--no-textconv"];
        let args: Vec<&str> = vast.iter().chain(soort).chain(&["--"]).chain(&paden).copied().collect();
        let uit = draai::vraag(map, &args, Loop { genoeg: Some(MEEST), ..Loop::tot(LEZEN) });
        uit.map(|u| String::from_utf8_lossy(&u.uit).into_owned()).unwrap_or_default()
    };
    let mut tekst = if paden.is_empty() { String::new() } else { diff(&["HEAD"]) };
    if tekst.is_empty() && !paden.is_empty() {
        tekst = diff(&[]);
    }
    let mut eind = tekst.len().min(MEEST);
    while !tekst.is_char_boundary(eind) {
        eind -= 1;
    }
    // ook een token midden in gewone code gaat niet mee
    let tekst = logboek::schoon(&zonder_sleutels(&tekst[..eind]));
    format!(
        "Write the commit message for these changes: one line, in the same language and style as the earlier messages, \
         or in English if there are none. Give only the message, without quotes.\n\nEarlier messages:\n{}\n\nChanged:\n{wat}\nDiff:\n{tekst}",
        git(map, &["log", "-8", "--format=%s"]),
    )
}

/// Een commitbericht van één regel, geschreven door Claude. Claude draait buiten de repo, zodat er geen sessie bij dit
/// project bijkomt. Gaat `stop` aan, dan stopt Claude.
pub fn bericht(map: &Path, gekozen: &[Wijziging], stop: &AtomicBool) -> Result<String, Fout> {
    let prompt = vraag(map, gekozen);
    let mut cmd = programma::commando("claude");
    // kaal: zonder tools, MCP, skills en instellingen, en een korte systeemprompt; scheelt de helft
    cmd.args(["-p", "--model", "haiku", "--tools", "", "--strict-mcp-config", "--disable-slash-commands", "--no-session-persistence"])
        .args(["--setting-sources", "", "--system-prompt", "You write commit messages."])
        .current_dir(std::env::temp_dir());
    let uit = draai::draai(cmd, Loop { invoer: Some(prompt.into_bytes()), stop: Some(stop), ..Loop::tot(WACHT) })?;
    let tekst = String::from_utf8_lossy(&uit.uit).into_owned();
    if !uit.gelukt {
        // zonder wat Claude schreef: dat kan uit de diff komen, en deze fout gaat naar het logboek
        return Err(Fout::new(Soort::Anders, uit.fout.trim()));
    }
    let regel = tekst.lines().map(|l| l.trim().trim_matches(['"', '`', '\''])).find(|l| !l.is_empty());
    regel.map(str::to_string).ok_or_else(|| Fout::new(Soort::Anders, "leeg antwoord"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git::proef::*;

    #[test]
    fn herkent_geheimen() {
        for pad in [".env", "app/.env.local", "prod.env", "x/server.PEM", "id_ed25519", "aws_credentials.json", "a/.aws/config", "config/secrets.yml", "secrets/db.txt", ".npmrc"] {
            assert!(geheim(pad), "{pad}");
        }
        for pad in ["src/main.rs", "README.md", "src/environment.ts", "keyboard.rs", "docs/env.md"] {
            assert!(!geheim(pad), "{pad}");
        }
    }

    #[test]
    fn sleutels_in_code_gaan_niet_mee() {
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
        ] {
            assert!(!zonder_sleutels(tekst).contains("GEHEIM"), "{tekst}: {}", zonder_sleutels(tekst));
        }
        assert_eq!(zonder_sleutels("+ token: \"x1\",\n+ naam: \"blijft\""), "+ token: ***,\n+ naam: \"blijft\"");
        for tekst in ["+let naam = \"main\";", "+const token = lees();", "+password = \"\";"] {
            assert_eq!(zonder_sleutels(tekst), tekst);
        }
    }

    #[test]
    fn geheimen_en_bestanden_zonder_vinkje_gaan_niet_mee() {
        let map = repo("vraag");
        for (naam, inhoud) in [(".env", "WW=oud"), ("b.txt", "b"), ("oud.pem", "sleutel")] {
            schrijf(&map, naam, inhoud);
        }
        commit_pad(&map, "alles", &[".env", "b.txt", "oud.pem"]);
        schrijf(&map, "a.txt", "zichtbaar\ntoken = abcdef12345\nconst apiKey = \"tussen-tekens\";\n");
        schrijf(&map, "b.txt", "zonder vinkje");
        schrijf(&map, ".env", "WW=heelgeheim");
        g(&map, &["mv", "oud.pem", "gewoon.txt"]);
        let gekozen: Vec<Wijziging> = super::super::wijzigingen(&map).unwrap().into_iter().filter(|w| w.pad != "b.txt").collect();
        assert_eq!(gekozen.len(), 3);
        let tekst = vraag(&map, &gekozen);
        assert!(tekst.contains("zichtbaar") && tekst.contains("M .env") && tekst.contains("eerste"), "{tekst}");
        for weg in ["heelgeheim", "zonder vinkje", "sleutel", "abcdef12345", "tussen-tekens"] {
            assert!(!tekst.contains(weg), "{weg}: {tekst}");
        }
        weg(&map);
    }
}
