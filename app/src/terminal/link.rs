//! Wat er in de terminal met ⌘-klik opent: een url, of een pad dat bestaat.

use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

use alacritty_terminal::{
    grid::Dimensions,
    index::{Column, Line, Point as CellPoint},
    term::{Term, cell::Flags},
};
use gpui_kit::App;

#[derive(Clone, PartialEq, Debug)]
pub enum Doel {
    Url(String),
    Pad(PathBuf),
}

#[derive(Clone, PartialEq)]
pub struct Link {
    pub start: CellPoint,
    pub end: CellPoint,
    pub doel: Doel,
}

/// Zoveel regels boven en onder de muis kan een link hoogstens doorlopen.
const REGELS: i32 = 50;

/// Opent het doel. Wat door te openen iets kan starten, toont Jera alleen in Finder: een klik op een
/// pad in de uitvoer van een programma voert nooit iets uit.
pub fn open(doel: &Doel, cx: &mut App) {
    match doel {
        Doel::Url(url) => cx.open_url(url),
        Doel::Pad(pad) => {
            // Een link telt als het bestand waar hij heen wijst.
            let Ok(pad) = pad.canonicalize() else { return };
            if crate::documenten::open(&pad, cx) {
                return;
            }
            if start_iets(&pad) { cx.reveal_path(&pad) } else { cx.open_with_system(&pad) }
        }
    }
}

/// Of het openen van `pad` code kan starten of een instelling kan installeren.
fn start_iets(pad: &Path) -> bool {
    // Wat macOS bij het openen uitvoert, installeert of doorstuurt, ook zonder het recht om uit te voeren.
    // Een .py hoort erbij: na het installeren van Python opent die in Python Launcher, die hem uitvoert.
    const SOORTEN: [&str; 38] = [
        "action", "app", "appex", "applescript", "bundle", "command", "configprofile", "definition", "dmg", "download",
        "fileloc", "inetloc", "iso", "jar", "jnlp", "kext", "mobileconfig", "mpkg", "osax", "pkg", "plugin", "prefpane",
        "py", "pyw", "qlgenerator", "safariextz", "saver", "scpt", "scptd", "service", "shortcut", "terminal", "tool",
        "url", "webloc", "wflow", "workflow", "xip",
    ];
    let soort = pad.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    let Ok(meta) = std::fs::metadata(pad) else { return true };
    SOORTEN.contains(&soort.as_str()) || (meta.is_file() && meta.permissions().mode() & 0o111 != 0)
}

/// De link op een plek: wat het programma zelf als link opgaf (OSC 8), een url, of een pad dat
/// bestaat. Een pad of url kan over meer regels doorlopen.
pub fn link_at<T>(term: &Term<T>, point: CellPoint, dir: &Path) -> Option<Link> {
    let grid = term.grid();
    let last = grid.last_column();
    let doorlopend = |line: i32| grid[Line(line)][last].flags.contains(Flags::WRAPLINE);
    let mut first = point.line.0;
    while first > grid.topmost_line().0.max(point.line.0 - REGELS) && doorlopend(first - 1) {
        first -= 1;
    }
    let mut end = point.line.0;
    while end < grid.bottommost_line().0.min(point.line.0 + REGELS) && doorlopend(end) {
        end += 1;
    }

    let opgegeven = grid[point].hyperlink();
    let mut cells: Vec<(char, CellPoint)> = Vec::new();
    let mut eigen: Option<(CellPoint, CellPoint)> = None;
    for line in first..=end {
        for col in 0..grid.columns() {
            let cell = &grid[Line(line)][Column(col)];
            let plek = CellPoint::new(Line(line), Column(col));
            if opgegeven.is_some() && cell.hyperlink() == opgegeven {
                eigen = Some((eigen.map_or(plek, |(start, _)| start), plek));
            }
            if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                cells.push((cell.c, plek));
                // Een accent dat los achter zijn letter staat hoort bij de naam.
                cells.extend(cell.zerowidth().into_iter().flatten().map(|c| (*c, plek)));
            }
        }
    }
    if let (Some(link), Some((start, end))) = (opgegeven, eigen) {
        return Some(Link { start, end, doel: opgegeven_doel(link.uri())? });
    }

    let grens = |c: char| c.is_whitespace() || "\"'`()[]{}<>│|,".contains(c);
    let i = cells.iter().position(|(_, p)| *p == point)?;
    if grens(cells[i].0) {
        return None;
    }
    let mut a = i;
    while a > 0 && !grens(cells[a - 1].0) {
        a -= 1;
    }
    let mut b = i;
    while b + 1 < cells.len() && !grens(cells[b + 1].0) {
        b += 1;
    }
    // Een leesteken aan het eind hoort bij de zin.
    while b > a && ".:;!?".contains(cells[b].0) {
        b -= 1;
    }
    if i > b {
        return None;
    }

    let tekst: String = cells[a..=b].iter().map(|(c, _)| c).collect();
    let doel = if web(&tekst) {
        Doel::Url(tekst)
    } else {
        // Een regelnummer erachter, zoals `src/main.rs:12`, hoort niet bij het pad.
        let pad = tekst.split(':').next()?;
        if !pad.chars().any(char::is_alphanumeric) {
            return None;
        }
        let pad = match pad.strip_prefix("~/") {
            Some(rest) => crate::thuis().join(rest),
            None => dir.join(pad),
        };
        Doel::Pad(pad.exists().then_some(pad)?)
    };
    Some(Link { start: cells[a].1, end: cells[b].1, doel })
}

fn web(tekst: &str) -> bool {
    tekst.starts_with("https://") || tekst.starts_with("http://")
}

/// Het doel van een link die het programma opgaf. Alleen het web en bestanden op deze Mac: een ander
/// soort link kan een app starten.
fn opgegeven_doel(uri: &str) -> Option<Doel> {
    if web(uri) {
        return Some(Doel::Url(uri.to_string()));
    }
    // `file://<computer>/pad`; de naam van de computer telt niet.
    let pad = uri.strip_prefix("file://")?;
    let pad = PathBuf::from(crate::documenten::ontcijfer(&pad[pad.find('/')?..]));
    pad.exists().then_some(Doel::Pad(pad))
}

#[cfg(test)]
mod tests {
    use super::super::tests::term;
    use super::*;

    fn at<T>(term: &Term<T>, line: i32, col: usize) -> Option<Doel> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        link_at(term, CellPoint::new(Line(line), Column(col)), dir).map(|l| l.doel)
    }

    #[::core::prelude::v1::test]
    fn links() {
        let t = term("zie src/main.rs:12, en `Cargo.toml`.", 80);
        assert!(matches!(at(&t, 0, 6), Some(Doel::Pad(p)) if p.ends_with("src/main.rs")));
        assert!(matches!(at(&t, 0, 25), Some(Doel::Pad(p)) if p.ends_with("Cargo.toml")));
        assert_eq!(at(&t, 0, 1), None); // "zie" bestaat niet
        assert_eq!(at(&t, 0, 3), None); // spatie
        let t = term("open http://localhost:3000/a.", 80);
        assert_eq!(at(&t, 0, 10), Some(Doel::Url("http://localhost:3000/a".into())));
        // Doorlopend over twee regels.
        let t = term("xx https://example.com/abcdef", 12);
        assert_eq!(at(&t, 1, 2), Some(Doel::Url("https://example.com/abcdef".into())));
    }

    #[::core::prelude::v1::test]
    fn link_van_het_programma() {
        let link = |uri: &str| at(&term(&format!("\x1b]8;;{uri}\x1b\\hier klikken\x1b]8;;\x1b\\ rest"), 80), 0, 6);
        assert_eq!(link("https://example.com/a"), Some(Doel::Url("https://example.com/a".into())));
        let map = env!("CARGO_MANIFEST_DIR");
        assert_eq!(link(&format!("file://mac.local{map}/Cargo%2Etoml")), Some(Doel::Pad(format!("{map}/Cargo.toml").into())));
        // Een ander soort link start een app.
        for uri in ["ssh://host", "x-apple.systempreferences:a", "javascript:alert(1)", "file://", "file:///bestaat/niet"] {
            assert_eq!(link(uri), None, "{uri}");
        }
    }

    #[::core::prelude::v1::test]
    fn openen_start_niets() {
        let map = std::env::temp_dir().join(format!("jera-link-{}", std::process::id()));
        std::fs::create_dir_all(map.join("Kwaad.app")).unwrap();
        for (naam, rechten, start) in [
            ("a.txt", 0o644, false),
            ("main.rs", 0o644, false),
            ("a.command", 0o644, true),
            ("A.TERMINAL", 0o644, true),
            ("script", 0o755, true),
            ("foto.png", 0o644, false),
        ] {
            let pad = map.join(naam);
            std::fs::write(&pad, "").unwrap();
            std::fs::set_permissions(&pad, std::fs::Permissions::from_mode(rechten)).unwrap();
            assert_eq!(start_iets(&pad), start, "{naam}");
        }
        assert!(start_iets(&map.join("Kwaad.app")));
        assert!(!start_iets(&map));
        assert!(start_iets(&map.join("weg")));
        std::fs::remove_dir_all(map).unwrap();
    }
}
