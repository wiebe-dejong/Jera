//! De testhulp achter `--features schermafdruk`: beelden van het venster en nagespeelde invoer.

use std::{
    io::Write,
    path::PathBuf,
    time::{Duration, Instant},
};

use gpui_kit::*;

use crate::venster::Jera;

/// JERA_SHOT=pad bewaart elke seconde het venster als afbeelding.
/// JERA_TYPE=stap|stap typt de stappen een voor een in de gekozen sessie, vanaf acht seconden.
/// In een stap staat \\r voor Enter en \\e voor Escape. Een stap met @ ervoor gaat naar
/// `Jera::test_stap`. "muis x y" zet de muis op die plek, "klik x y" klikt daar en "toets x"
/// drukt die toets in zoals het toetsenbord en laat hem los. "elders x" doet dat in het andere venster
/// dat het laatst openging, en "actie jera::Sneltoetsen" doet wat dat onderdeel van het menu doet.
/// "rechts x y" opent daar het menu en "boom pad" bewaart wat een schermlezer van het venster ziet. "code n" en "code n option" geven toets n van het
/// toetsenbord (14 is e) aan macOS, zodat ook dode toetsen en invoermethodes meedoen. "sleep x y x y" sleept van de ene plek naar de
/// andere, "drop x y pad" zet dat bestand daar neer zoals vanuit Finder, "boven x y pad" sleept het
/// daarheen zonder los te laten. Met JERA_FILM loopt in plaats hiervan `film`.
pub fn start(window: &mut Window, cx: &mut Context<Jera>) {
    if let Ok(map) = std::env::var("JERA_FILM") {
        film(map.into(), window, cx);
        return;
    }
    let shot = std::env::var("JERA_SHOT").ok();
    let typed = std::env::var("JERA_TYPE").unwrap_or_default();
    let mut steps: Vec<String> = typed
        .split('|')
        .filter(|step| !step.is_empty())
        .map(|step| step.replace("\\r", "\r").replace("\\e", "\x1b"))
        .rev()
        .collect();
    // JERA_GROOTTE=900x700|1300x800 zet het venster na het typen op die maten, 30 ms na elkaar,
    // zoals bij slepen aan de rand. JERA_GROOTTE_NA=seconden: wanneer, standaard 8.
    let mut maten: Vec<Size<Pixels>> = std::env::var("JERA_GROOTTE")
        .unwrap_or_default()
        .split('|')
        .filter_map(|maat| {
            let (w, h) = maat.split_once('x')?;
            Some(size(px(w.parse().ok()?), px(h.parse().ok()?)))
        })
        .rev()
        .collect();
    let maten_na: usize =
        std::env::var("JERA_GROOTTE_NA").ok().and_then(|na| na.parse().ok()).unwrap_or(8);
    cx.spawn_in(window, async move |this, cx| {
        for tick in 1.. {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            let step = if tick >= 8 { steps.pop() } else { None };
            if tick >= maten_na && steps.is_empty() {
                while let Some(maat) = maten.pop() {
                    let _ = this.update_in(cx, |_, window, _| window.resize(maat));
                    cx.background_executor().timer(Duration::from_millis(30)).await;
                }
            }
            // "muis x y" zet de muis op die plek in het venster, in punten.
            let step = match step.as_deref().and_then(|s| s.strip_prefix("muis ")) {
                Some(plek) => {
                    if let Some((x, y)) = plek.split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                        let _ = cx.update(|window, cx| {
                            let event = MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Modifiers::default() };
                            window.dispatch_event(PlatformInput::MouseMove(event), cx);
                        });
                    }
                    None
                }
                None => step,
            };
            let step = match step {
                Some(stap) if stap.starts_with("code ") => {
                    let mut delen = stap[5..].split(' ');
                    if let Some(code) = delen.next().and_then(|code| code.parse().ok()) {
                        toetscode(code, delen.next() == Some("option"));
                    }
                    None
                }
                Some(stap) if stap.starts_with("toets ") => {
                    if let Ok(toets) = Keystroke::parse(Box::leak(stap[6..].to_string().into_boxed_str())) {
                        let _ = cx.update(|window, cx| druk(toets, window, cx));
                    }
                    None
                }
                Some(stap) if stap.starts_with("elders ") => {
                    if let Ok(toets) = Keystroke::parse(Box::leak(stap[7..].to_string().into_boxed_str())) {
                        let _ = cx.update(|window, cx| {
                            let ander = cx.windows().into_iter().rfind(|ander| *ander != window.window_handle());
                            ander.map(|ander| ander.update(cx, |_, window, cx| druk(toets, window, cx)))
                        });
                    }
                    None
                }
                Some(stap) if stap.starts_with("actie ") => {
                    let _ = cx.update(|window, cx| match cx.build_action(&stap[6..], None) {
                        Ok(actie) => window.dispatch_action(actie, cx),
                        Err(fout) => eprintln!("actie: {fout}"),
                    });
                    None
                }
                Some(stap) if stap.starts_with("rechts ") => {
                    if let Some((x, y)) = stap[7..].split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                        let _ = cx.update(|window, cx| {
                            let neer = MouseDownEvent { button: MouseButton::Right, position: point(px(x), px(y)), modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
                            window.dispatch_event(PlatformInput::MouseDown(neer), cx);
                        });
                    }
                    None
                }
                Some(stap) if stap.starts_with("boom ") => {
                    vraag_boom();
                    // De eerste keer maakt pas het volgende beeld de boom.
                    for _ in 0..2 {
                        let _ = cx.update(|window, cx| {
                            window.refresh();
                            window.draw(cx).clear(cx);
                        });
                        cx.background_executor().timer(Duration::from_millis(200)).await;
                    }
                    let _ = cx.update(|window, _| std::fs::write(&stap[5..], window.debug_a11y_tree_json().unwrap_or_default()));
                    None
                }
                Some(stap) if stap.starts_with("klik ") => {
                    if let Some((x, y)) = stap[5..].split_once(' ').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?))) {
                        let _ = cx.update(|window, cx| {
                            let position = point(px(x), px(y));
                            let neer = MouseDownEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1, first_mouse: false };
                            window.dispatch_event(PlatformInput::MouseDown(neer), cx);
                            let op = MouseUpEvent { button: MouseButton::Left, position, modifiers: Modifiers::default(), click_count: 1 };
                            window.dispatch_event(PlatformInput::MouseUp(op), cx);
                        });
                    }
                    None
                }
                Some(stap) if stap.starts_with("sleep ") => {
                    let p: Vec<f32> = stap[6..].split(' ').filter_map(|n| n.parse().ok()).collect();
                    if let [x1, y1, x2, y2] = p[..] {
                        let (van, naar) = (point(px(x1), px(y1)), point(px(x2), px(y2)));
                        let beweeg = |position| PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers: Modifiers::default() });
                        let stappen = [
                            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position: van, modifiers: Modifiers::default(), click_count: 1, first_mouse: false }),
                            beweeg(van + point(px(10.0), px(10.0))),
                            beweeg(naar),
                            PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: naar, modifiers: Modifiers::default(), click_count: 1 }),
                        ];
                        // Na elke stap een beeld: wat het indrukken of bewegen verandert, geldt pas dan.
                        for stap in stappen {
                            let _ = cx.update(|window, cx| {
                                window.dispatch_event(stap, cx);
                                window.draw(cx).clear(cx);
                            });
                            cx.background_executor().timer(Duration::from_millis(30)).await;
                        }
                    }
                    None
                }
                Some(stap) if stap.starts_with("drop ") || stap.starts_with("boven ") => {
                    let los = stap.starts_with("drop ");
                    let mut delen = stap.splitn(4, ' ').skip(1);
                    if let (Some(Ok(x)), Some(Ok(y)), Some(pad)) =
                        (delen.next().map(str::parse), delen.next().map(str::parse), delen.next())
                    {
                        let _ = cx.update(|window, cx| {
                            let position = point(px(x), px(y));
                            let paths = ExternalPaths([PathBuf::from(pad)].into_iter().collect());
                            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Entered { position, paths }), cx);
                            window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Pending { position }), cx);
                            if los {
                                window.dispatch_event(PlatformInput::FileDrop(FileDropEvent::Submit { position }), cx);
                            }
                        });
                    }
                    None
                }
                step => step,
            };
            let shot = shot.clone();
            let gedaan = this.update_in(cx, |jera, window, cx| {
                match step {
                    Some(step) if step.starts_with('@') => jera.test_stap(&step[1..], window, cx),
                    Some(step) => {
                        if let Some(terminal) = jera.gekozen_terminal() {
                            terminal.read(cx).write(step.into_bytes());
                        }
                    }
                    None => {}
                }
            });
            // Zelf tekenen: slaapt het scherm of is het venster bedekt, dan doet macOS dat niet.
            let _ = cx.update(|window, cx| {
                let Some(path) = shot else { return };
                window.draw(cx).clear(cx);
                match window.render_to_image() {
                    Ok(image) => {
                        // Eerst ernaast, zodat wie de afbeelding leest nooit een halve krijgt.
                        let tijdelijk = format!("{path}.tmp.png");
                        if image.save(&tijdelijk).is_ok() {
                            let _ = std::fs::rename(&tijdelijk, &path);
                        }
                    }
                    Err(fout) => eprintln!("schermafdruk: {fout}"),
                }
            });
            if gedaan.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Een toets, neer en op: een knop doet zijn werk bij het loslaten van Enter of spatie.
pub fn druk(toets: Keystroke, window: &mut Window, cx: &mut App) {
    // Van een Enter maakt `dispatch_keystroke` ook tekst in het veld; macOS doet dat niet.
    if toets.key == "enter" {
        let neer = KeyDownEvent { keystroke: toets.clone(), is_held: false, prefer_character_input: false };
        window.dispatch_event(PlatformInput::KeyDown(neer), cx);
    } else {
        window.dispatch_keystroke(toets.clone(), cx);
    }
    window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: toets }), cx);
}

/// Geeft een toets aan het venster zoals macOS dat doet, zonder hem naar andere apps te sturen.
fn toetscode(code: u16, option: bool) {
    use objc2::{class, encode::{Encoding, RefEncode}, msg_send, runtime::AnyObject};
    use std::ffi::c_void;
    #[repr(C)]
    struct CGEvent(c_void);
    // Veilig: zo heet het type in de aanroep van AppKit.
    unsafe impl RefEncode for CGEvent {
        const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(bron: *const c_void, code: u16, neer: bool) -> *mut CGEvent;
        fn CGEventSetFlags(event: *mut CGEvent, vlaggen: u64);
    }
    // Veilig: op de main thread, met een venster dat bestaat zolang de testhulp loopt.
    unsafe {
        let event = CGEventCreateKeyboardEvent(std::ptr::null(), code, true);
        CGEventSetFlags(event, if option { 1 << 19 } else { 0 });
        let event: *mut AnyObject = msg_send![class!(NSEvent), eventWithCGEvent: event];
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let vensters: *mut AnyObject = msg_send![app, windows];
        let venster: *mut AnyObject = msg_send![vensters, firstObject];
        let vlak: *mut AnyObject = msg_send![venster, firstResponder];
        // Ook als een andere app vooraan staat.
        let invoer: *mut AnyObject = msg_send![vlak, inputContext];
        let _: () = msg_send![invoer, activate];
        let _: () = msg_send![vlak, keyDown: event];
    }
}

/// Vraagt het venster om zijn onderdelen zoals een schermlezer dat doet. Vanaf dan houdt GPUI de boom bij.
fn vraag_boom() {
    use objc2::{class, msg_send, runtime::AnyObject};
    // Veilig: op de main thread, met een venster dat bestaat zolang de testhulp loopt.
    unsafe {
        let app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let vensters: *mut AnyObject = msg_send![app, windows];
        let venster: *mut AnyObject = msg_send![vensters, firstObject];
        let vlak: *mut AnyObject = msg_send![venster, contentView];
        let _: *mut AnyObject = msg_send![vlak, accessibilityChildren];
    }
}

/// Beelden per seconde van een opname.
const TEMPO: f64 = 30.0;

pub fn filmt() -> bool {
    std::env::var_os("JERA_FILM").is_some()
}

/// JERA_FILM=map neemt elk venster op een vaste klok op, voor `proef/film/`. Het draaiboek staat in
/// `draaiboek` in die map: per regel het aantal seconden na de start en een stap. "naar x y duur"
/// beweegt de muis, "neer" en "op" zijn de knop, "toets x" en "@stap" werken als in `start`,
/// "typ tekst" typt in de gekozen sessie, "einde" stopt Jera.
///
/// Per venster komt er een bestand `n.beelden`, met per beeld de tijd (f64), het vak dat veranderde
/// en de maat van het venster (zes keer u32: x, y, breed, hoog, venster breed, venster hoog) en de
/// pixels van dat vak. In `verloop` staan de muis en de stappen met hun tijd.
fn film(map: PathBuf, window: &mut Window, cx: &mut Context<Jera>) {
    let mut stappen: Vec<(f64, String)> = std::fs::read_to_string(map.join("draaiboek"))
        .unwrap_or_default()
        .lines()
        .filter_map(|regel| regel.split_once(' ').and_then(|(tijd, stap)| Some((tijd.parse().ok()?, stap.to_string()))))
        .collect();
    stappen.reverse();
    let hoofd = window.window_handle();
    // Tot Jera stopt.
    std::mem::forget(crate::meet::wakker(None));
    cx.spawn_in(window, async move |this, cx| {
        let Ok(mut verloop) = std::fs::File::create(map.join("verloop")) else { return };
        let mut opnames: Vec<(AnyWindowHandle, Opname)> = Vec::new();
        let (mut muis, mut ingedrukt) = ((600.0f64, 420.0f64), false);
        // Waar de muis vandaan komt, waar hij heen gaat, en wanneer hij vertrok met hoe lang het duurt.
        let mut reis: Option<[(f64, f64); 3]> = None;
        let begin = Instant::now();
        let mut beeld = 0.0;
        loop {
            let wacht = beeld / TEMPO - begin.elapsed().as_secs_f64();
            cx.background_executor().timer(Duration::from_secs_f64(wacht.max(0.001))).await;
            let nu = begin.elapsed().as_secs_f64();
            let mut knop = None;
            while stappen.last().is_some_and(|(tijd, _)| *tijd <= nu) {
                let Some((_, stap)) = stappen.pop() else { break };
                let _ = writeln!(verloop, "stap {nu:.4} {stap}");
                let (woord, rest) = stap.split_once(' ').unwrap_or((&stap, ""));
                match woord {
                    "naar" => {
                        let p: Vec<f64> = rest.split(' ').filter_map(|n| n.parse().ok()).collect();
                        if let [x, y, duur] = p[..] {
                            reis = Some([muis, (x, y), (nu, duur)]);
                        }
                    }
                    "neer" | "op" => knop = Some(woord == "neer"),
                    "toets" => {
                        if let Ok(toets) = Keystroke::parse(Box::leak(rest.to_string().into_boxed_str())) {
                            let _ = cx.update(|window, cx| window.dispatch_keystroke(toets, cx));
                        }
                    }
                    "typ" => {
                        let _ = this.update(cx, |jera, cx| {
                            if let Some(terminal) = jera.gekozen_terminal() {
                                terminal.read(cx).write(rest.replace("\\r", "\r").into_bytes());
                            }
                        });
                    }
                    // Zonder de vraag over sessies die nog bezig zijn.
                    "einde" => std::process::exit(0),
                    _ => {
                        let _ = this.update_in(cx, |jera, window, cx| jera.test_stap(stap.trim_start_matches('@'), window, cx));
                    }
                }
            }
            let mut bewoog = false;
            if let Some([van, naar, (vertrek, duur)]) = reis {
                let deel = ((nu - vertrek) / duur.max(0.001)).clamp(0.0, 1.0);
                let zacht = deel * deel * deel * (deel * (deel * 6.0 - 15.0) + 10.0);
                muis = (van.0 + (naar.0 - van.0) * zacht, van.1 + (naar.1 - van.1) * zacht);
                bewoog = true;
                if deel >= 1.0 {
                    reis = None;
                }
            }
            let _ = writeln!(verloop, "muis {nu:.4} {:.2} {:.2}", muis.0, muis.1);
            let _ = cx.update(|window, cx| {
                let position = point(px(muis.0 as f32), px(muis.1 as f32));
                let (button, modifiers) = (MouseButton::Left, Modifiers::default());
                if bewoog {
                    let pressed_button = ingedrukt.then_some(button);
                    window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button, modifiers }), cx);
                }
                match knop {
                    Some(true) => {
                        let neer = MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false };
                        window.dispatch_event(PlatformInput::MouseDown(neer), cx);
                    }
                    Some(false) => {
                        let op = MouseUpEvent { button, position, modifiers, click_count: 1 };
                        window.dispatch_event(PlatformInput::MouseUp(op), cx);
                    }
                    None => {}
                }
                ingedrukt = knop.unwrap_or(ingedrukt);
            });
            let gelukt = cx.update(|window, cx| {
                for venster in cx.windows() {
                    let nummer = opnames.iter().position(|(ander, _)| *ander == venster).unwrap_or_else(|| {
                        opnames.push((venster, Opname::nieuw(map.join(format!("{}.beelden", opnames.len())))));
                        opnames.len() - 1
                    });
                    let opname = &mut opnames[nummer].1;
                    if venster == hoofd {
                        opname.neem(nu, window, cx);
                    } else {
                        let _ = venster.update(cx, |_, window, cx| opname.neem(nu, window, cx));
                    }
                }
            });
            if gelukt.is_err() {
                return;
            }
            // Was een beeld te laat, dan slaat de opname het over; de tijd staat bij elk beeld.
            beeld = (begin.elapsed().as_secs_f64() * TEMPO).floor() + 1.0;
        }
    })
    .detach();
}

/// De opname van een venster: alleen wat sinds het vorige beeld veranderde gaat naar de schijf.
struct Opname {
    uit: Option<std::fs::File>,
    vorige: Vec<u8>,
}

impl Opname {
    fn nieuw(pad: PathBuf) -> Self {
        Self { uit: std::fs::File::create(pad).ok(), vorige: Vec::new() }
    }

    fn neem(&mut self, tijd: f64, window: &mut Window, cx: &mut App) {
        let Some(uit) = &mut self.uit else { return };
        window.refresh();
        window.draw(cx).clear(cx);
        let Ok(beeld) = window.render_to_image() else { return };
        let (w, h) = (beeld.width() as usize, beeld.height() as usize);
        let nieuw = beeld.into_raw();
        let mut vak = (0, 0, w, h);
        if self.vorige.len() == nieuw.len() {
            let rij = |y: usize| y * w * 4..(y + 1) * w * 4;
            let anders = |y: &usize| nieuw[rij(*y)] != self.vorige[rij(*y)];
            let Some(boven) = (0..h).find(anders) else { return };
            let onder = (boven..h).rev().find(anders).unwrap_or(boven);
            let (mut links, mut rechts) = (w, 0);
            for y in boven..=onder {
                let (a, b) = (&nieuw[rij(y)], &self.vorige[rij(y)]);
                if let Some(x) = a.iter().zip(b).position(|(a, b)| a != b) {
                    links = links.min(x / 4);
                }
                if let Some(x) = a.iter().zip(b).rposition(|(a, b)| a != b) {
                    rechts = rechts.max(x / 4);
                }
            }
            vak = (links, boven, rechts + 1 - links, onder + 1 - boven);
        }
        let mut blok = tijd.to_le_bytes().to_vec();
        for getal in [vak.0, vak.1, vak.2, vak.3, w, h] {
            blok.extend((getal as u32).to_le_bytes());
        }
        for y in vak.1..vak.1 + vak.3 {
            blok.extend(&nieuw[(y * w + vak.0) * 4..(y * w + vak.0 + vak.2) * 4]);
        }
        let _ = uit.write_all(&blok);
        self.vorige = nieuw;
    }
}
