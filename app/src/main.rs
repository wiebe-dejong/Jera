//! Jera: Claude Code-sessies draaien en overzien.
//!
//! Gebruik: cargo run -- [map ...]. De tabs en sessies van de vorige keer komen terug.
//! Elke map krijgt een Claude-sessie als er nog geen terugkwam; is er niets, dan staat Openen open.

extern crate gpui_kit as gpui;

mod agents;
mod antigravity;
mod artifacts;
mod bestandsicoon;
mod claude;
mod codex;
mod crash;
mod dialoog;
mod bewerk;
mod buiten;
mod documenten;
mod enkel;
mod gebo;
mod git;
mod gitpaneel;
mod herstart;
mod instellingen;
mod klaar;
mod laptop;
mod logboek;
#[cfg(feature = "schermafdruk")]
mod meet;
mod melden;
mod meldingen;
mod openen;
mod opslag;
mod osc7501;
mod oud;
mod poorten;
mod programma;
mod render;
mod status;
mod taal;
mod terminal;
#[cfg(feature = "schermafdruk")]
mod testhulp;
mod thema;
mod toegankelijk;
mod update;
mod venster;

use std::{borrow::Cow, path::PathBuf};

use gpui_kit::*;

use venster::Jera;

/// De thuismap: `HOME`, anders die van het account.
pub fn thuis() -> PathBuf {
    std::env::home_dir().filter(|map| map.is_absolute()).unwrap_or_else(|| PathBuf::from("/var/empty"))
}

/// De map uit `JERA_GEGEVENS`: om een build naast de gewone Jera te proberen. Jera bewaart dan alles
/// daar en werkt zichzelf niet bij. Een relatief pad telt niet, want een sessie heeft een andere map.
pub fn proefmap() -> Option<PathBuf> {
    std::env::var_os("JERA_GEGEVENS").map(PathBuf::from).filter(|map| map.is_absolute())
}

/// Waar Jera zijn gegevens bewaart. Een debug-build is de test-Jera en heeft een eigen map.
pub fn gegevens() -> PathBuf {
    if let Some(map) = proefmap() {
        return map;
    }
    let map = if cfg!(debug_assertions) { "Jera-test" } else { "Jera" };
    thuis().join("Library/Application Support").join(map)
}

const LETTERS: [&[u8]; 5] = [
    include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Italic.ttf"),
    include_bytes!("../fonts/JetBrainsMono-Bold.ttf"),
    include_bytes!("../fonts/JetBrainsMono-BoldItalic.ttf"),
    include_bytes!("../fonts/JetBrainsMono-SemiBold.ttf"),
];

fn main() {
    // `--version` noemt de versie. De updater vraagt die aan een nieuwe build voor hij hem neerzet.
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("{}", update::versie());
        return;
    }

    // Een onbruikbare `JERA_GEGEVENS` mag niet stil bij de echte gegevens uitkomen.
    if std::env::var_os("JERA_GEGEVENS").is_some() && proefmap().is_none() {
        eprintln!("JERA_GEGEVENS must be an absolute path.");
        std::process::exit(2);
    }
    // `--gegevens` noemt de map waar deze build zijn gegevens bewaart, en of hij zichzelf bijwerkt.
    if std::env::args().nth(1).as_deref() == Some("--gegevens") {
        println!("{}\nupdater: {}", gegevens().display(), if update::aan() { "aan" } else { "uit" });
        return;
    }

    // Start Jera vanuit een Claude-sessie, dan erven de sessies de kenmerken van die sessie,
    // en bewaart Claude Code hun gesprek niet.
    for (naam, _) in std::env::vars() {
        if naam == "CLAUDECODE" || naam.starts_with("CLAUDE_CODE_") {
            // Veilig: er draait nog geen andere thread.
            unsafe { std::env::remove_var(naam) };
        }
    }

    let mappen: Vec<PathBuf> = std::env::args()
        .skip(1)
        .map(|map| std::path::absolute(&map).unwrap_or(map.into()))
        .collect();

    // JERA_SVG=pad: schrijf het git-paneel van de eerste map als SVG, zonder venster
    #[cfg(feature = "schermafdruk")]
    if let Ok(uit) = std::env::var("JERA_SVG") {
        let licht = std::env::var("JERA_THEMA").as_deref() == Ok("licht");
        let svg = mappen.first().and_then(|map| gitpaneel::svg(map, licht, 852.0));
        match svg.map(|svg| std::fs::write(uit, svg)) {
            Some(Ok(())) => {}
            uitkomst => eprintln!("JERA_SVG: {uitkomst:?}"),
        }
        return;
    }

    crash::vang();
    // Voor de updater: die telt een start en plaatst een versie, en dat doet een tweede Jera niet.
    let enkel = match enkel::neem(&gegevens(), &mappen) {
        enkel::Start::Eerste(enkel) => enkel,
        enkel::Start::Overgenomen => return,
        enkel::Start::GeenAntwoord => {
            logboek::noteer("start", "er draait al een Jera met deze gegevens, en die antwoordt niet");
            eprintln!("Jera is already open.");
            std::process::exit(1);
        }
    };
    // Het slot blijft van deze Jera tot hij stopt.
    let (_slot, luister) = (enkel.slot, enkel.luister);
    update::bij_start();
    let gestopt = crash::begin();
    logboek::noteer("start", &format!("Jera {}, macOS {}", update::VERSIE, crash::sysctl("kern.osproductversion").unwrap_or_default()));
    std::thread::spawn(programma::lees_path);

    gpui_kit::application().run(move |cx| {
        gpui_kit::init(cx);
        // Eerst de toetsen: het menu toont ze.
        documenten::init(cx);
        instellingen::init(cx);
        // Zonder deze letter tekent macOS met een andere.
        if let Err(fout) = cx.text_system().add_fonts(LETTERS.iter().map(|bytes| Cow::Borrowed(*bytes)).collect()) {
            logboek::noteer("start", &format!("letters: {fout}"));
        }
        cx.on_app_quit(|_| {
            crash::einde();
            async {}
        })
        .detach();

        #[allow(unused_mut)]
        let mut maat = size(px(1280.0), px(800.0));
        // JERA_START=900x700 opent het venster op die maat.
        #[cfg(feature = "schermafdruk")]
        if let Some((w, h)) = std::env::var("JERA_START").ok().and_then(|m| {
            let (w, h) = m.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        }) {
            maat = size(px(w), px(h));
        }
        let bounds = Bounds::centered(None, maat, cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(venster::KLEINST),
            titlebar: Some(TitlebarOptions {
                title: Some("Jera".into()),
                appears_transparent: true,
                traffic_light_position: Some(point(px(14.0), px(11.0))),
            }),
            ..Default::default()
        };
        let geopend = gpui_kit::open_window(options, cx, |window, cx| {
            // Wat in Documenten niet bewaard is, vraagt Jera ook als dit venster dichtgaat.
            window.on_window_should_close(cx, |_, cx| !documenten::houd_tegen(cx));
            let jera = cx.new(|cx| {
                dock_icoon(window);
                thema::zet_kit(window, cx);
                cx.observe_window_appearance(window, |_, window, cx| {
                    dock_icoon(window);
                    thema::zet_kit(window, cx);
                    cx.notify();
                })
                .detach();
                let mut jera = Jera::new(window, cx);
                let terug = jera.herstel(window, cx);
                if mappen.is_empty() && !terug {
                    jera.toon_openen(false, window, cx);
                }
                jera.open_mappen(mappen, window, cx);
                Jera::volg_wijzigingen(cx);
                Jera::volg(window, cx);
                Jera::volg_tweede(luister, window, cx);
                #[cfg(feature = "schermafdruk")]
                testhulp::start(window, cx);
                #[cfg(feature = "schermafdruk")]
                meet::start(window, cx);
                // JERA_DOC=pad|pad opent die bestanden bij de start in Documenten.
                #[cfg(feature = "schermafdruk")]
                if let Ok(paden) = std::env::var("JERA_DOC") {
                    cx.defer(move |cx| {
                        for pad in paden.split('|') {
                            documenten::open(std::path::Path::new(pad), cx);
                        }
                    });
                }
                jera
            });
            cx.new(|cx| melden::Hoofd::new(jera, gestopt, window, cx))
        });
        let hoofd = match geopend {
            Ok((hoofd, _)) => hoofd,
            Err(fout) => {
                logboek::noteer("start", &format!("venster: {fout}"));
                cx.quit();
                return;
            }
        };
        #[cfg(feature = "schermafdruk")]
        crash::proef(cx);
        update::venster_open(cx);
        // Jera stopt als het hoofdvenster dichtgaat, niet als Documenten dichtgaat.
        cx.on_window_closed(move |cx, venster| {
            if venster == hoofd.window_id() {
                cx.quit();
            }
        })
        .detach();
        naar_voren(cx);
    });
}

/// Haalt Jera naar voren. Een proef die beelden maakt of meet, haalt niemand uit zijn werk.
pub fn naar_voren(cx: &App) {
    #[cfg(feature = "schermafdruk")]
    if std::env::var_os("JERA_SHOT").is_some() || meet::aan() {
        return;
    }
    cx.activate(true);
}

/// Het icoon in het Dock, donker of licht zoals macOS.
fn dock_icoon(window: &Window) {
    use objc2::{AllocAnyThread, MainThreadMarker};
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::NSData;
    let png: &[u8] = match window.appearance() {
        WindowAppearance::Light | WindowAppearance::VibrantLight => include_bytes!("../iconen/dock-licht.png"),
        WindowAppearance::Dark | WindowAppearance::VibrantDark => include_bytes!("../iconen/dock.png"),
    };
    let Some(mtm) = MainThreadMarker::new() else { return };
    let Some(beeld) = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(png)) else { return };
    // Veilig: een geldig NSImage, op de main thread.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&beeld)) };
}

/// Zet op het Dock-icoon hoeveel sessies op mij wachten.
pub fn dock_getal(wachten: usize) {
    use objc2_foundation::NSString;
    let Some(mtm) = objc2::MainThreadMarker::new() else { return };
    let tekst = dock_tekst(wachten, cfg!(debug_assertions)).map(|tekst| NSString::from_str(&tekst));
    objc2_app_kit::NSApplication::sharedApplication(mtm).dockTile().setBadgeLabel(tekst.as_deref());
}

/// Bij nul staat er niets. Op de test-Jera staat altijd `test`.
fn dock_tekst(wachten: usize, test: bool) -> Option<String> {
    match (wachten, test) {
        (0, false) => None,
        (n, false) => Some(n.to_string()),
        (0, true) => Some("test".into()),
        (n, true) => Some(format!("test {n}")),
    }
}

#[cfg(test)]
#[::core::prelude::v1::test]
fn getal_op_het_dock_icoon() {
    let teksten = [(0, false), (3, false), (0, true), (2, true)].map(|(n, test)| dock_tekst(n, test));
    assert_eq!(teksten, [None, Some("3".into()), Some("test".into()), Some("test 2".into())]);
}
