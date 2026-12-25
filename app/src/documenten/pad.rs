//! Een klik op een bestand, waar in Jera ook: een ⌘-klik in de terminal, een link in markdown, de
//! bestandsboom en een artifact.

use std::{os::unix::fs::PermissionsExt, path::Path};

use gpui_kit::App;

/// Opent `pad` in Documenten, of anders in de app die macOS ervoor heeft. Wat door te openen iets kan
/// starten, toont Jera alleen in Finder: een klik op een bestand voert nooit iets uit.
pub fn open_pad(pad: &Path, cx: &mut App) {
    // Een link telt als het bestand waar hij heen wijst.
    let Ok(pad) = pad.canonicalize() else { return };
    if super::open(&pad, cx) {
        return;
    }
    if start_iets(&pad) { cx.reveal_path(&pad) } else { cx.open_with_system(&pad) }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn openen_start_niets() {
        let map = std::env::temp_dir().join(format!("jera-pad-{}", std::process::id()));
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
