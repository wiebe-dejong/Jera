//! Eén terminal: `alacritty_terminal` als kern, zelf getekend in GPUI.
//! Met de kleuren en maten van het design system.

mod invoer;
mod link;
mod shell;
mod tekenen;
mod tekens;

use std::{
    borrow::Cow,
    ops::Range,
    os::unix::process::ExitStatusExt,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event as TermEvent, EventListener, WindowSize},
    event_loop::{EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Boundary, Column, Direction, Line, Point as CellPoint, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{ClipboardType, Config, Osc52, Term, TermMode, search::RegexSearch},
    vte::{self, ansi::Processor},
};
use gpui_kit::{
    base::input::{Input, InputEvent, InputState},
    prelude::FluentBuilder,
    *,
};

use crate::instellingen;
use crate::opslag::slot;
use crate::status::Gelezen;
use crate::taal::t;
use crate::thema::{self, Thema};
use crate::toegankelijk::{knop, veld_naam};
use crate::venster::menuvak;
use invoer::{Toets, muis_bytes, plak_bytes, sleep_bytes, tekst_bytes, toets, vraagt_muis, vraagt_slepen, wiel_bytes};
use link::{Link, link_at};
use shell::Proxy;
use tekenen::{Cursor, InWording, default_rgb, letter};

#[derive(Clone, Copy)]
struct Grid {
    cols: usize,
    rows: usize,
}

impl Dimensions for Grid {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// Waar het raster staat en hoe groot een cel is. Gezet bij het tekenen.
#[derive(Clone, Copy, Default)]
struct Metrics {
    origin: Point<Pixels>,
    cell_w: Pixels,
    cell_h: Pixels,
    /// De eerste maat is gezet.
    gemeten: bool,
    /// Een nieuwe maat (kolommen, regels) en sinds wanneer die gelijk blijft.
    wacht: Option<(usize, usize, Instant)>,
    /// Waar de cursor staat, voor het venster van een invoermethode.
    cursor: Option<Bounds<Pixels>>,
}

/// Zo lang moet een nieuwe maat gelijk blijven voordat het programma hem krijgt.
/// Bij elke nieuwe maat tekent Claude Code alles opnieuw; tijdens slepen zou dat
/// tientallen keren gebeuren, en de tussenversies blijven dan in beeld staan.
const RUST_NA_SLEPEN: Duration = Duration::from_millis(150);

/// Zo lang staat de cursor aan, en zo lang uit.
const KNIPPER: Duration = Duration::from_millis(500);

/// Staat de muis tijdens slepen boven of onder het raster, dan scrolt de terminal zo vaak.
const ROL_TIK: Duration = Duration::from_millis(50);

/// Stopt een programma zo snel na de start zonder dat er iets getypt is, dan ging er iets mis.
const METEEN: Duration = Duration::from_secs(2);

/// De breedte van het zoekveld.
const B_ZOEK: f32 = 280.0;

/// Zoveel regels scrolt een tik hoogstens, hoe ver de muis ook van het raster staat.
const ROL_MAX: usize = 10;

pub enum TerminalEvent {
    /// Het programma heeft een andere titel gezet.
    Titel,
    /// Het programma start opnieuw in dezelfde terminal.
    Gestart,
    /// Het programma is gestopt, ook als de terminal blijft staan.
    Einde,
    /// De terminal mag weg.
    Gestopt,
}

/// Het programma stopte, maar er staat iets in beeld wat ik moet zien.
struct Einde {
    /// De code waarmee het stopte. Leeg als het niet startte.
    code: Option<i32>,
}

/// Het zoekveld van ⌘F.
struct Zoek {
    invoer: Entity<InputState>,
    /// De tekst staat nergens.
    niets: bool,
    _volg: Subscription,
}

/// Wat het programma zelf meldt met OSC 7501. Leeg zolang het niets meldde.
#[derive(Default)]
struct Gemeld {
    stand: Option<Gelezen>,
    gesprek: Option<String>,
}

pub struct TerminalView {
    /// De map van de sessie: daar horen relatieve paden bij.
    dir: PathBuf,
    /// Waarmee de sessie start. Leeg als de terminal de shell zelf is.
    commando: String,
    proxy: Proxy,
    _meldingen: Task<()>,
    gestart: Instant,
    /// De code van het programma dat net stopte.
    code: Option<i32>,
    einde: Option<Einde>,
    zoek: Option<Zoek>,
    /// Wat een invoermethode nog aan het maken is: het accent van Option-e, of Chinees.
    in_wording: String,
    /// De link onder de muis terwijl ⌘ is ingedrukt. Gezet bij het tekenen.
    link: Option<Link>,
    /// Alles is gekozen met ⌘A. Tekent het programma een regel opnieuw, dan wist de kern
    /// de selectie; zolang dit aan staat, komt ze bij elk tekenen terug.
    alles: bool,
    metrics: Arc<Mutex<Metrics>>,
    term: Arc<FairMutex<Term<Proxy>>>,
    /// Leeg als de terminal niet is gestart.
    pty: Option<EventLoopSender>,
    pub focus: FocusHandle,
    /// Hoe deze terminal heet voor een schermlezer. Dat weet het venster: de titel en de status.
    pub naam: SharedString,
    /// De titel die het programma zet, leeg tot het dat doet.
    pub title: String,
    /// Het pid van de shell die het programma start. Leeg als de terminal niet is gestart.
    pub pid: Option<u32>,
    /// Staat in de omgeving van alles wat in deze terminal start, zie `poorten::kenmerk`.
    pub kenmerk: String,
    gemeld: Arc<Mutex<Gemeld>>,
    /// Ik heb in deze terminal getypt of geplakt.
    pub getypt: bool,
    scroll_rest: f32,
    /// Het thema van de laatste keer tekenen, voor antwoorden op kleurvragen.
    thema: &'static Thema,
    /// De terminal heeft de focus in een actief venster: de cursor knippert.
    knippert: bool,
    /// De cursor is nu te zien.
    cursor_aan: bool,
    _knipper: Task<()>,
    /// De linkerknop is ingedrukt na een klik in de terminal: de selectie volgt de muis,
    /// ook buiten het raster en buiten het venster.
    slepen: bool,
    /// Het programma vraagt om de muis (Codex, Gebo, htop): klikken en slepen gaan naar hem. De cel
    /// (kolom en regel in beeld, vanaf 0) waar de muis het laatst was.
    doorgegeven: Option<(usize, usize)>,
    /// Waar de muis het laatst stond tijdens slepen.
    muis: Point<Pixels>,
    /// De terminal scrolt vanzelf, omdat de muis tijdens slepen boven of onder het raster staat.
    rolt: bool,
    _rol: Task<()>,
}

impl EventEmitter<TerminalEvent> for TerminalView {}

impl TerminalView {
    pub fn new(dir: PathBuf, command: &str, cx: &mut Context<Self>) -> Self {
        let kenmerk = crate::poorten::kenmerk(&dir);
        let mut view = Self {
            dir,
            commando: command.to_string(),
            proxy: Proxy::new(flume::unbounded().0),
            _meldingen: Task::ready(()),
            gestart: Instant::now(),
            code: None,
            einde: None,
            zoek: None,
            in_wording: String::new(),
            link: None,
            alles: false,
            metrics: Arc::default(),
            term: Arc::new(FairMutex::new(Term::new(config(), &Grid { cols: 100, rows: 30 }, Proxy::new(flume::unbounded().0)))),
            pty: None,
            focus: cx.focus_handle(),
            naam: "terminal".into(),
            title: String::new(),
            pid: None,
            kenmerk,
            gemeld: Arc::default(),
            getypt: false,
            scroll_rest: 0.0,
            thema: &thema::DONKER,
            knippert: false,
            cursor_aan: true,
            _knipper: Task::ready(()),
            slepen: false,
            doorgegeven: None,
            muis: Point::default(),
            rolt: false,
            _rol: Task::ready(()),
        };
        view.start(cx);
        view
    }

    /// Waarmee `opnieuw` deze terminal start. Wat er nu draait, merkt er niets van.
    pub fn zet_commando(&mut self, commando: String) {
        self.commando = commando;
    }

    /// Start het commando in een lege terminal, ook als er al een draaide die stopte.
    fn start(&mut self, cx: &mut Context<Self>) {
        let (events_tx, events_rx) = flume::unbounded();
        self.proxy = Proxy::new(events_tx);
        let grid = {
            let term = self.term.lock();
            Grid { cols: term.columns(), rows: term.screen_lines() }
        };
        self.term = Arc::new(FairMutex::new(Term::new(config(), &grid, self.proxy.clone())));
        self.metrics = Arc::default();
        self.gemeld = Arc::default();
        (self.code, self.einde, self.link, self.alles, self.getypt) = (None, None, None, false, false);
        self.gestart = Instant::now();
        self.title.clear();

        let options = shell::opties(crate::programma::shell(), &self.commando, &self.dir, &self.kenmerk);
        let size = WindowSize { num_lines: grid.rows as u16, num_cols: grid.cols as u16, cell_width: 8, cell_height: 16 };
        // Start de terminal niet, dan staat de fout in deze terminal; de andere sessies draaien door.
        match shell::start(&options, size, self.term.clone(), self.proxy.clone(), self.gemeld.clone()) {
            Ok((pty, pid)) => (self.pty, self.pid) = (Some(pty), Some(pid)),
            Err(fout) => {
                crate::logboek::noteer("terminal", &format!("start niet: {fout}"));
                let tekst = format!("{} {fout}\r\n", t("De terminal start niet:", "The terminal does not start:"));
                Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut *self.term.lock(), tekst.as_bytes());
                (self.pty, self.pid) = (None, None);
                self.einde = Some(Einde { code: None });
            }
        }

        self._meldingen = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Ok(event) = events_rx.recv_async().await {
                if this.update(cx, |view, cx| view.on_term_event(event, cx)).is_err() {
                    break;
                }
            }
        });
        cx.notify();
    }

    /// Start het commando opnieuw, na een einde dat bleef staan.
    fn opnieuw(&mut self, cx: &mut Context<Self>) {
        self.start(cx);
        cx.emit(TerminalEvent::Gestart);
        if self.pid.is_none() {
            cx.emit(TerminalEvent::Einde);
        }
    }

    /// Of de terminal is blijven staan nadat het programma stopte.
    pub fn blijft(&self) -> bool {
        self.einde.is_some()
    }

    /// Of er een programma draait dat met de terminal stopt. In een gewone terminal is dat wat er nu
    /// vooraan staat; de shell zelf telt niet.
    pub fn loopt(&self) -> bool {
        self.pid.is_some_and(|pid| !self.commando.is_empty() || shell::voorgrond(pid))
    }

    /// Het programma stopte. Ging er iets mis, dan blijft de terminal staan met wat er in beeld was.
    fn gestopt(&mut self, cx: &mut Context<Self>) {
        (self.pty, self.pid) = (None, None);
        // Wat het programma het laatst meldde, geldt niet meer.
        *slot(&self.gemeld) = Gemeld::default();
        self.stop_slepen();
        self.in_wording.clear();
        cx.emit(TerminalEvent::Einde);
        let code = self.code.unwrap_or_default();
        if !blijft_staan(&self.commando, code, self.gestart.elapsed(), self.getypt) {
            cx.emit(TerminalEvent::Gestopt);
            return;
        }
        crate::logboek::noteer("terminal", &format!("programma gestopt met code {code}"));
        self.einde = Some(Einde { code: Some(code) });
        cx.emit(TerminalEvent::Titel);
        cx.notify();
    }

    /// Zet de cursor aan. Met de focus knippert hij vanaf nu opnieuw, zonder staat hij stil.
    fn knipper(&mut self, cx: &mut Context<Self>) {
        self.cursor_aan = true;
        if !self.knippert {
            self._knipper = Task::ready(());
            return;
        }
        self._knipper = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                cx.background_executor().timer(KNIPPER).await;
                let wissel = this.update(cx, |view, cx| {
                    view.cursor_aan = !view.cursor_aan;
                    cx.notify();
                });
                if wissel.is_err() {
                    break;
                }
            }
        });
    }

    /// De stand die het programma zelf meldt met OSC 7501. Leeg zolang het niets meldde.
    pub fn gemeld(&self) -> Option<Gelezen> {
        slot(&self.gemeld).stand
    }

    /// Het id van het gesprek waarin Gebo het laatst werkte.
    pub fn gesprek(&self) -> Option<String> {
        slot(&self.gemeld).gesprek.clone()
    }

    /// Stopt het programma, zie `Drop` van `Pty`.
    pub fn stop(&self) {
        if let Some(pty) = &self.pty {
            let _ = pty.send(Msg::Shutdown);
        }
    }

    pub fn write(&self, bytes: Vec<u8>) {
        if let Some(pty) = self.pty.as_ref().filter(|_| !bytes.is_empty()) {
            let _ = pty.send(Msg::Input(Cow::Owned(bytes)));
        }
    }

    fn on_term_event(&mut self, event: TermEvent, cx: &mut Context<Self>) {
        match event {
            TermEvent::Wakeup => cx.notify(),
            // Antwoorden van de terminal op vragen van het programma.
            TermEvent::PtyWrite(text) => self.write(text.into_bytes()),
            TermEvent::ColorRequest(index, format) => {
                let color = self.term.lock().colors()[index]
                    .unwrap_or_else(|| default_rgb(index, self.thema));
                self.write(format(color).into_bytes());
            }
            TermEvent::Title(_) | TermEvent::ResetTitle => {
                if let Some(titel) = self.proxy.neem_titel().filter(|titel| *titel != self.title) {
                    self.title = titel;
                    cx.emit(TerminalEvent::Titel);
                }
            }
            // Een programma mag iets op het klembord zetten (OSC 52). Lezen mag het nooit, zie `config`.
            TermEvent::ClipboardStore(ClipboardType::Clipboard, tekst) => {
                cx.write_to_clipboard(ClipboardItem::new_string(tekst));
            }
            // Een signaal telt als 128 plus zijn nummer, zoals in een shell.
            TermEvent::ChildExit(status) => {
                self.code = status.code().or_else(|| status.signal().map(|signaal| 128 + signaal));
            }
            TermEvent::Exit => self.gestopt(cx),
            _ => {}
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let mode = *self.term.lock().mode();
        if key.modifiers.platform {
            if self.on_command(key, mode, window, cx) {
                cx.stop_propagation();
            }
            return;
        }
        if self.einde.is_some() {
            if key.key == "enter" {
                self.opnieuw(cx);
                cx.stop_propagation();
            }
            return;
        }
        // Shift met Page Up en Page Down bladert door de geschiedenis.
        if key.modifiers.shift && !mode.contains(TermMode::ALT_SCREEN) {
            let blad = match key.key.as_str() {
                "pageup" => Some(Scroll::PageUp),
                "pagedown" => Some(Scroll::PageDown),
                _ => None,
            };
            if let Some(blad) = blad {
                self.term.lock().scroll_display(blad);
                cx.notify();
                cx.stop_propagation();
                return;
            }
        }
        match toets(key, mode) {
            Toets::Bytes(bytes) => self.typ(bytes, cx),
            // Een letter die ik vasthoud herhaalt; van macOS zou er een lijst met accenten komen.
            Toets::Tekst if event.is_held && self.in_wording.is_empty() => {
                self.typ(tekst_bytes(key.key_char.as_deref().unwrap_or_default().trim_end_matches('\u{a0}')), cx)
            }
            // De tekst komt bij `replace_text_in_range`.
            Toets::Tekst | Toets::Niets => return,
        }
        cx.stop_propagation();
    }

    /// Een toets met ⌘. Geeft of de terminal er iets mee deed.
    fn on_command(&mut self, key: &Keystroke, mode: TermMode, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key.key.as_str() {
            "c" => {
                self.kies_alles();
                if let Some(text) = self.term.lock().selection_to_string() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
            }
            "a" => {
                self.alles = true;
                self.kies_alles();
                cx.notify();
            }
            "k" => {
                // De geschiedenis gaat weg; het scherm maakt het programma zelf leeg met Ctrl+L,
                // zodat het zich daarna opnieuw tekent.
                {
                    let mut term = self.term.lock();
                    term.grid_mut().clear_history();
                    term.selection = None;
                }
                self.alles = false;
                self.write(vec![0x0c]);
                cx.notify();
            }
            "f" => self.open_zoek(window, cx),
            "=" | "+" => instellingen::zet_lettergrootte(Some(1.0), cx),
            "-" => instellingen::zet_lettergrootte(Some(-1.0), cx),
            "0" => instellingen::zet_lettergrootte(None, cx),
            // Ctrl-⌘-spatie, de emoji-kiezer van macOS.
            "space" if key.modifiers.control => window.show_character_palette(),
            "v" if self.einde.is_none() => {
                let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                    return false;
                };
                self.typ(plak_bytes(&text, mode), cx);
            }
            _ => return false,
        }
        true
    }

    /// Stuurt wat ik typte of plakte naar het programma, en laat het eind van de uitvoer zien.
    fn typ(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) {
        if bytes.is_empty() {
            return;
        }
        {
            let mut term = self.term.lock();
            term.scroll_display(Scroll::Bottom);
            term.selection = None;
        }
        self.alles = false;
        self.getypt = true;
        self.write(bytes);
        // Tijdens het typen blijft de cursor aan.
        self.knipper(cx);
        cx.notify();
    }

    /// Opent het zoekveld, of zet de cursor er weer in.
    fn open_zoek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.zoek.is_none() {
            let invoer = cx.new(|cx| {
                let mut invoer = InputState::new(window, cx);
                invoer.set_accessibility(veld_naam(t("zoek in terminal", "find in terminal")));
                invoer
            });
            let volg = cx.subscribe_in(&invoer, window, |view, _, event, _, cx| match event {
                InputEvent::Change => view.zoek_verder(None, cx),
                // Enter gaat omhoog, naar wat er eerder stond; Shift-Enter weer omlaag.
                InputEvent::PressEnter { shift, .. } => {
                    view.zoek_verder(Some(if *shift { Direction::Right } else { Direction::Left }), cx)
                }
                _ => {}
            });
            self.zoek = Some(Zoek { invoer, niets: false, _volg: volg });
        }
        if let Some(zoek) = &self.zoek {
            zoek.invoer.update(cx, |invoer, cx| invoer.focus(window, cx));
        }
        cx.notify();
    }

    fn zoek_verder(&mut self, kant: Option<Direction>, cx: &mut Context<Self>) {
        let Some(zoek) = &mut self.zoek else { return };
        let tekst = zoek.invoer.read(cx).value().to_string();
        self.alles = false;
        zoek.niets = !zoek_in(&mut self.term.lock(), &tekst, kant) && !tekst.is_empty();
        cx.notify();
    }

    fn sluit_zoek(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.zoek = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Kiest alles, ook wat weggescrold is, als dat met ⌘A gevraagd is.
    fn kies_alles(&self) {
        if !self.alles {
            return;
        }
        let mut term = self.term.lock();
        let (start, end) = (term.topmost_line(), term.bottommost_line());
        let mut selection = Selection::new(SelectionType::Simple, CellPoint::new(start, Column(0)), Side::Left);
        selection.update(CellPoint::new(end, term.last_column()), Side::Right);
        term.selection = Some(selection);
    }

    /// De cel onder de muis, en of de muis links of rechts in die cel staat.
    fn cell_at(&self, position: Point<Pixels>) -> Option<(CellPoint, Side)> {
        let metrics = *slot(&self.metrics);
        cel_onder(&self.term.lock(), &metrics, position)
    }

    /// De kolom en regel in beeld onder de muis, vanaf 0.
    fn plek(&self, position: Point<Pixels>) -> Option<(usize, usize)> {
        let (point, _) = self.cell_at(position)?;
        let offset = self.term.lock().grid().display_offset() as i32;
        Some((point.column.0, (point.line.0 + offset).max(0) as usize))
    }

    /// De link onder de muis, als de muis boven het raster staat.
    fn link_onder(&self, position: Point<Pixels>) -> Option<Link> {
        let (point, _) = self.cell_at(position)?;
        let m = *slot(&self.metrics);
        let term = self.term.lock();
        let binnen = position.x >= m.origin.x
            && position.y >= m.origin.y
            && position.x < m.origin.x + m.cell_w * term.columns() as f32
            && position.y < m.origin.y + m.cell_h * term.screen_lines() as f32;
        if !binnen {
            return None;
        }
        link_at(&term, point, &self.dir)
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        if event.modifiers.platform {
            if let Some(link) = self.link_onder(event.position) {
                link::open(&link.doel, cx);
            }
            return;
        }
        let Some((point, side)) = self.cell_at(event.position) else {
            return;
        };
        self.alles = false;
        self.slepen = true;
        self.muis = event.position;
        // Met ⇧ selecteert Jera zelf, zoals in andere terminals.
        let mode = *self.term.lock().mode();
        if vraagt_muis(mode) && !event.modifiers.shift {
            if let Some(cel) = self.plek(event.position) {
                self.term.lock().selection = None;
                self.doorgegeven = Some(cel);
                self.write(muis_bytes(mode, 0, cel, false));
            }
            cx.notify();
            return;
        }
        // Eén klik: per teken. Twee: per woord. Drie: per regel.
        let kind = match event.click_count {
            2 => SelectionType::Semantic,
            3 => SelectionType::Lines,
            _ => SelectionType::Simple,
        };
        self.term.lock().selection = Some(Selection::new(kind, point, side));
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        // Met ⌘ ingedrukt toont het tekenen de link onder de muis.
        if event.modifiers.platform || self.link.is_some() {
            cx.notify();
        }
    }

    /// De muis beweegt ergens tijdens slepen: het eind van de selectie gaat mee, en boven of
    /// onder het raster gaat de terminal vanzelf scrollen.
    fn sleep(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        if !self.slepen {
            return;
        }
        if event.pressed_button != Some(MouseButton::Left) {
            // Het loslaten is gemist.
            self.stop_slepen();
            return;
        }
        self.muis = event.position;
        if let Some(van) = self.doorgegeven {
            // Het programma scrolt zelf mee zolang de muis bij de rand staat.
            let mode = *self.term.lock().mode();
            if let Some(naar) = self.plek(event.position).filter(|naar| *naar != van) {
                self.doorgegeven = Some(naar);
                if vraagt_slepen(mode) {
                    self.write(sleep_bytes(mode, van, naar));
                }
            }
            return;
        }
        if let Some((point, side)) = self.cell_at(event.position) {
            if let Some(selection) = self.term.lock().selection.as_mut() {
                selection.update(point, side);
            }
        }
        let m = *slot(&self.metrics);
        if !self.rolt && regels_per_tik(&m, self.term.lock().screen_lines(), event.position.y) != 0 {
            self.rolt = true;
            self._rol = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor().timer(ROL_TIK).await;
                    let door = this.update(cx, |view, cx| {
                        let m = *slot(&view.metrics);
                        view.rolt = view.slepen && rol_tik(&mut view.term.lock(), &m, view.muis);
                        cx.notify();
                        view.rolt
                    });
                    if !matches!(door, Ok(true)) {
                        break;
                    }
                }
            });
        }
        cx.notify();
    }

    fn stop_slepen(&mut self) {
        if let Some(cel) = self.doorgegeven.take() {
            let mode = *self.term.lock().mode();
            if vraagt_muis(mode) {
                self.write(muis_bytes(mode, 0, cel, true));
            }
        }
        self.slepen = false;
        self.rolt = false;
        self._rol = Task::ready(());
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        let line = px(16.0);
        self.scroll_rest += f32::from(event.delta.pixel_delta(line).y) / f32::from(line);
        let lines = self.scroll_rest.trunc();
        self.scroll_rest -= lines;
        if lines == 0.0 {
            return;
        }
        let mode = *self.term.lock().mode();
        let cel = self.plek(event.position).unwrap_or((0, 0));
        match wiel_bytes(mode, lines > 0.0, lines.abs() as usize, cel) {
            Some(bytes) => self.write(bytes),
            None => {
                self.term.lock().scroll_display(Scroll::Delta(lines as i32));
                cx.notify();
            }
        }
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Pas nu telt nieuwe uitvoer weer. Een sessie die niet in beeld is, meldt zich zo een keer en
        // laat het venster daarna met rust.
        self.proxy.gezien();
        let thema = thema::thema(window);
        self.thema = thema;
        let focus = self.focus.is_focused(window);
        #[allow(unused_mut)]
        let mut vooraan = window.is_window_active();
        #[cfg(feature = "schermafdruk")]
        (vooraan |= crate::meet::vooraan());
        let knippert = focus && vooraan;
        if knippert != self.knippert {
            self.knippert = knippert;
            self.knipper(cx);
        }
        if !focus {
            self.in_wording.clear();
        }
        let cursor = match knippert {
            _ if self.einde.is_some() => Cursor::Weg,
            false => Cursor::Open,
            true if self.cursor_aan => Cursor::Vol,
            true => Cursor::Weg,
        };
        self.kies_alles();
        self.link = if window.modifiers().platform { self.link_onder(window.mouse_position()) } else { None };
        let link = self.link.as_ref().map(|link| (link.start, link.end));
        let term = self.term.clone();
        let pty = self.pty.clone();
        let metrics = self.metrics.clone();
        let in_wording = self.in_wording.clone();
        let slepen = self.slepen.then(|| cx.weak_entity());
        let (view, focus) = (cx.entity(), self.focus.clone());
        // De tekst in beeld, alleen als er een schermlezer meekijkt: elk beeld opnieuw lezen kost tijd.
        let tekst = window.is_a11y_active().then(|| zichtbare_tekst(&self.term.lock()));
        let vlak = div()
            .id("terminal")
            .role(Role::Terminal)
            .aria_label(self.naam.clone())
            .when_some(tekst, |d, tekst| d.aria_value(tekst))
            .flex_1()
            .min_h_0()
            .w_full()
            .key_context("Terminal")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            // Een tik op het trackpad laat los voor het volgende beeld: dan luistert het venster nog niet.
            .on_mouse_up(MouseButton::Left, cx.listener(|view, _, _, _| view.stop_slepen()))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            .when(self.link.is_some(), |div| div.cursor_pointer())
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, view), cx);
                        paint(bounds, &term, pty.as_ref(), &metrics, thema, cursor, link, &in_wording, window, cx);
                        // Tijdens slepen luistert de terminal naar het hele venster: de div
                        // hoort de muis alleen zolang die erboven staat.
                        if let Some(view) = slepen {
                            let bij_loslaten = view.clone();
                            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture {
                                    let _ = view.update(cx, |view, cx| view.sleep(event, cx));
                                }
                            });
                            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                                    let _ = bij_loslaten.update(cx, |view, _| view.stop_slepen());
                                }
                            });
                        }
                    },
                )
                .size_full(),
            );
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(thema.bg))
            .child(vlak)
            .children(self.einde.as_ref().map(|einde| eindregel(einde, thema, cx)))
            .children(self.zoek.as_ref().map(|zoek| zoekveld(zoek, thema, cx)))
    }
}

/// De regel onder een terminal waarvan het programma stopte.
fn eindregel(einde: &Einde, th: &Thema, cx: &mut Context<TerminalView>) -> impl IntoElement {
    let staat = match einde.code {
        Some(code) => format!("{} {code}", t("gestopt met code", "stopped with code")),
        None => t("niet gestart", "not started").to_string(),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(thema::GAP))
        .h(px(thema::H_RIJ))
        .px(px(thema::TAB_PAD))
        .border_t(px(thema::LIJN))
        .border_color(rgb(th.line))
        .child(div().id("einde").role(Role::Status).aria_label(staat.clone()).flex_1().text_color(rgb(th.mute)).child(staat))
        .child(knop(th, "opnieuw", t("opnieuw", "restart")).on_click(cx.listener(|view, _, window, cx| {
            view.opnieuw(cx);
            window.focus(&view.focus, cx);
        })))
        .child(
            knop(th, "sluiten", t("sluiten", "close"))
                .on_click(cx.listener(|_, _, _, cx| cx.emit(TerminalEvent::Gestopt))),
        )
}

/// Het zoekveld, rechtsboven over de terminal, zodat het programma zijn maat houdt.
fn zoekveld(zoek: &Zoek, th: &Thema, cx: &mut Context<TerminalView>) -> impl IntoElement {
    menuvak(th)
        .absolute()
        .top(px(0.0))
        .right(px(thema::TAB_PAD))
        .w(px(B_ZOEK))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(thema::GAP))
                .px(px(thema::GAP))
                .child(div().flex_none().text_color(rgb(th.mute)).child(t("zoek", "find")))
                .child(div().flex_1().min_w_0().child(Input::new(&zoek.invoer)))
                .children(zoek.niets.then(|| div().flex_none().text_color(rgb(th.mute)).child(t("niets", "none")))),
        )
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .capture_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
            if event.keystroke.key == "escape" {
                cx.stop_propagation();
                view.sluit_zoek(window, cx);
            }
        }))
}

/// De tekst van een invoermethode: letters met een accent, Chinees, de emoji-kiezer, dicteren.
impl EntityInputHandler for TerminalView {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        let eind = utf16(&self.in_wording);
        Some(UTF16Selection { range: eind..eind, reversed: false })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        (!self.in_wording.is_empty()).then(|| 0..utf16(&self.in_wording))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.in_wording.clear();
        cx.notify();
    }

    fn paste(&mut self, item: ClipboardItem, _: &mut Window, cx: &mut Context<Self>) {
        let mode = *self.term.lock().mode();
        if let Some(tekst) = item.text().filter(|_| self.einde.is_none()) {
            self.typ(plak_bytes(&tekst, mode), cx);
        }
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, tekst: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.in_wording.clear();
        cx.notify();
        if self.einde.is_none() {
            self.typ(tekst_bytes(tekst), cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        tekst: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.einde.is_none() {
            self.in_wording = tekst.to_string();
            self.term.lock().scroll_display(Scroll::Bottom);
            cx.notify();
        }
    }

    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        slot(&self.metrics).cursor
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

fn utf16(tekst: &str) -> usize {
    tekst.encode_utf16().count()
}

/// De instellingen van de kern. Een programma mag het klembord vullen, nooit lezen: dat zou zonder dat
/// ik het zie bij wachtwoorden kunnen.
fn config() -> Config {
    Config { osc52: Osc52::OnlyCopy, ..Config::default() }
}

/// Of een terminal blijft staan nadat het programma stopte met `code`, na `duur`. Een sessie die ik
/// zelf afsloot gaat weg: met code 0, of met Ctrl-C of een ander stopsignaal. Een shell geeft bij het
/// afsluiten de code van zijn laatste commando, dus daarbij telt alleen of hij meteen stopte.
fn blijft_staan(commando: &str, code: i32, duur: Duration, getypt: bool) -> bool {
    const ZELF: [i32; 4] = [0, 128 + libc::SIGHUP, 128 + libc::SIGINT, 128 + libc::SIGTERM];
    let meteen = duur < METEEN && !getypt;
    meteen || (!commando.is_empty() && !ZELF.contains(&code))
}

/// De regels die in beeld zijn, zonder de lege onderaan.
fn zichtbare_tekst<T: EventListener>(term: &Term<T>) -> String {
    let boven = -(term.grid().display_offset() as i32);
    let eind = CellPoint::new(Line(boven + term.screen_lines() as i32 - 1), term.last_column());
    term.bounds_to_string(CellPoint::new(Line(boven), Column(0)), eind).trim_end().to_string()
}

/// Zoekt `tekst` en kiest wat er gevonden is: zonder `kant` het laatste, anders het volgende vanaf wat
/// er nu gekozen is. Hoofdletters tellen alleen als ik ze typ. Geeft of er iets is.
fn zoek_in<T: EventListener>(term: &mut Term<T>, tekst: &str, kant: Option<Direction>) -> bool {
    let nu = term.selection.take().and_then(|selection| selection.to_range(term));
    if tekst.is_empty() {
        return false;
    }
    let Ok(mut regex) = RegexSearch::new(&regex::escape(tekst)) else { return false };
    let eind = CellPoint::new(term.bottommost_line(), term.last_column());
    let (van, kant) = match (nu, kant) {
        (Some(nu), Some(Direction::Left)) => (nu.start.sub(term, Boundary::None, 1), Direction::Left),
        (Some(nu), Some(Direction::Right)) => (nu.end.add(term, Boundary::None, 1), Direction::Right),
        _ => (eind, Direction::Left),
    };
    let side = if kant == Direction::Left { Side::Right } else { Side::Left };
    let Some(gevonden) = term.search_next(&mut regex, van, kant, side, None) else { return false };
    let mut selection = Selection::new(SelectionType::Simple, *gevonden.start(), Side::Left);
    selection.update(*gevonden.end(), Side::Right);
    term.selection = Some(selection);
    term.scroll_to_point(*gevonden.start());
    true
}

/// Zet de maat van het raster en tekent het.
#[allow(clippy::too_many_arguments)]
fn paint(
    bounds: Bounds<Pixels>,
    term: &FairMutex<Term<Proxy>>,
    pty: Option<&EventLoopSender>,
    metrics: &Mutex<Metrics>,
    thema: &'static Thema,
    cursor: Cursor,
    link: Option<(CellPoint, CellPoint)>,
    in_wording: &str,
    window: &mut Window,
    cx: &mut App,
) {
    let letter = letter(instellingen::lettergrootte(), window);
    let (cell_w, cell_h) = (letter.cell_w, letter.cell_h);
    let pad_x = px(thema::TAB_PAD);
    let pad_y = px(thema::PAD);
    let cols = (f32::from(bounds.size.width - pad_x * 2.0) / f32::from(cell_w)) as usize;
    let rows = (f32::from(bounds.size.height - pad_y * 2.0) / f32::from(cell_h)) as usize;
    let (cols, rows) = (cols.max(2), rows.max(1));

    let origin = point(bounds.origin.x + pad_x, bounds.origin.y + pad_y);
    let mut term = term.lock();
    {
        let mut m = slot(metrics);
        m.origin = origin;
        m.cell_w = cell_w;
        m.cell_h = cell_h;
        let nieuw = (cols, rows) != (term.columns(), term.screen_lines());
        let nu = Instant::now();
        let klaar = match m.wacht {
            _ if !m.gemeten => true,
            Some((c, r, sinds)) if (c, r) == (cols, rows) => nu - sinds >= RUST_NA_SLEPEN,
            _ => {
                m.wacht = Some((cols, rows, nu));
                false
            }
        };
        if !nieuw {
            m.wacht = None;
        } else if klaar {
            m.gemeten = true;
            m.wacht = None;
            term.resize(Grid { cols, rows });
            if let Some(pty) = pty {
                let _ = pty.send(Msg::Resize(WindowSize {
                    num_lines: rows as u16,
                    num_cols: cols as u16,
                    cell_width: f32::from(cell_w) as u16,
                    cell_height: f32::from(cell_h) as u16,
                }));
            }
        } else {
            // Opnieuw tekenen tot de maat lang genoeg gelijk is gebleven.
            window.request_animation_frame();
        }
    }
    let beeld = tekenen::lees(&term, thema, link);
    drop(term);

    // Tijdens het wachten kan het oude raster breder zijn dan het vlak.
    let in_wording = (!in_wording.is_empty()).then_some(InWording(in_wording));
    let plek = window.with_content_mask(Some(ContentMask { bounds }), |window| {
        tekenen::teken(beeld, bounds, origin, letter, thema, cursor, in_wording, window, cx)
    });
    if plek.is_some() {
        slot(metrics).cursor = plek;
    }
    #[cfg(feature = "schermafdruk")]
    crate::meet::getekend(plek);
}

/// De cel onder de muis, en of de muis links of rechts in die cel staat. Buiten het raster
/// de dichtstbijzijnde cel in beeld.
fn cel_onder<T>(term: &Term<T>, metrics: &Metrics, position: Point<Pixels>) -> Option<(CellPoint, Side)> {
    if metrics.cell_w <= px(0.0) {
        return None;
    }
    let x = f32::from(position.x - metrics.origin.x) / f32::from(metrics.cell_w);
    let y = f32::from(position.y - metrics.origin.y) / f32::from(metrics.cell_h);
    let col = (x.max(0.0) as usize).min(term.columns() - 1);
    let row = (y.max(0.0) as usize).min(term.screen_lines() - 1);
    let line = Line(row as i32 - term.grid().display_offset() as i32);
    let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
    Some((CellPoint::new(line, Column(col)), side))
}

/// Hoeveel regels een tik scrolt als de muis tijdens slepen op hoogte `y` staat: positief
/// omhoog boven de eerste regel, negatief omlaag onder de laatste, 0 ertussen. Hoe verder
/// van de rand, hoe sneller.
fn regels_per_tik(metrics: &Metrics, regels: usize, y: Pixels) -> i32 {
    if metrics.cell_h <= px(0.0) {
        return 0;
    }
    let boven = metrics.origin.y;
    let onder = boven + metrics.cell_h * regels as f32;
    let (afstand, richting) = if y < boven {
        (boven - y, 1)
    } else if y >= onder {
        (y - onder, -1)
    } else {
        return 0;
    };
    let aantal = 1 + (f32::from(afstand) / f32::from(metrics.cell_h)) as usize;
    richting * aantal.min(ROL_MAX) as i32
}

/// Eén tik van het vanzelf scrollen tijdens slepen, met de muis op `muis`: de terminal scrolt
/// en het eind van de selectie komt op de cel onder de muis, in beeld. Geeft `false` als er
/// niets te scrollen is: de muis staat in het raster, het is het alt screen (daar is geen
/// geschiedenis), of de geschiedenis is op.
fn rol_tik<T: EventListener>(term: &mut Term<T>, metrics: &Metrics, muis: Point<Pixels>) -> bool {
    let stap = regels_per_tik(metrics, term.screen_lines(), muis.y);
    if stap == 0 || term.mode().contains(TermMode::ALT_SCREEN) {
        return false;
    }
    let voor = term.grid().display_offset();
    term.scroll_display(Scroll::Delta(stap));
    if term.grid().display_offset() == voor {
        return false;
    }
    if let Some((point, side)) = cel_onder(term, metrics, muis) {
        if let Some(selection) = term.selection.as_mut() {
            selection.update(point, side);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn term(tekst: &str, cols: usize) -> Term<Proxy> {
        let (tx, _rx) = flume::unbounded();
        let mut term = Term::new(Config::default(), &Grid { cols, rows: 5 }, Proxy::new(tx));
        Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut term, tekst.as_bytes());
        term
    }

    /// Een raster van 5 regels op y 12, regels van 20 px: van 12 tot 112.
    fn maat() -> Metrics {
        Metrics { origin: point(px(10.0), px(12.0)), cell_w: px(8.0), cell_h: px(20.0), ..Metrics::default() }
    }

    #[::core::prelude::v1::test]
    fn tempo_bij_slepen() {
        let m = maat();
        let tik = |y: f32| regels_per_tik(&m, 5, px(y));
        assert_eq!(tik(12.0), 0);
        assert_eq!(tik(111.9), 0);
        // Boven de eerste regel, ook in de marge.
        assert_eq!(tik(11.9), 1);
        assert_eq!(tik(0.0), 1);
        assert_eq!(tik(-8.0), 2);
        assert_eq!(tik(-1000.0), ROL_MAX as i32);
        // Onder de laatste regel.
        assert_eq!(tik(112.0), -1);
        assert_eq!(tik(131.0), -1);
        assert_eq!(tik(132.0), -2);
        assert_eq!(tik(5000.0), -(ROL_MAX as i32));
    }

    #[::core::prelude::v1::test]
    fn slepen_scrolt_de_geschiedenis_in() {
        let tekst: String = (0..20).map(|i| format!("regel {i}\r\n")).collect();
        let mut t = term(&tekst, 20);
        let m = maat();
        assert_eq!(t.grid().display_offset(), 0);
        // In beeld: regel 16 tot 19 en de lege regel van de cursor. Het begin op "regel 17".
        t.selection = Some(Selection::new(SelectionType::Simple, CellPoint::new(Line(1), Column(0)), Side::Left));
        // De muis net boven het raster, en net erin.
        assert!(!rol_tik(&mut t, &m, point(px(20.0), px(30.0))));
        assert!(rol_tik(&mut t, &m, point(px(10.0), px(5.0))));
        assert_eq!(t.grid().display_offset(), 1);
        assert!(rol_tik(&mut t, &m, point(px(10.0), px(-30.0))));
        // 42 px boven de rand: drie regels.
        assert_eq!(t.grid().display_offset(), 4);
        let gekozen = t.selection_to_string().unwrap();
        assert!(gekozen.starts_with("regel 12"), "{gekozen:?}");
        assert!(gekozen.contains("regel 16"), "{gekozen:?}");
        // Tot de geschiedenis op is.
        while rol_tik(&mut t, &m, point(px(10.0), px(-300.0))) {}
        assert_eq!(t.grid().display_offset(), t.grid().history_size());
        assert!(t.selection_to_string().unwrap().starts_with("regel 0"));
        // Onder het raster weer terug.
        assert!(rol_tik(&mut t, &m, point(px(10.0), px(200.0))));
        assert_eq!(t.grid().display_offset(), t.grid().history_size() - 5);
    }

    #[::core::prelude::v1::test]
    fn slepen_in_het_alt_screen_scrolt_niet() {
        let tekst: String = (0..20).map(|i| format!("regel {i}\r\n")).collect();
        let mut t = term(&(tekst + "\x1b[?1049h"), 20);
        t.selection = Some(Selection::new(SelectionType::Simple, CellPoint::new(Line(1), Column(0)), Side::Left));
        assert!(!rol_tik(&mut t, &maat(), point(px(10.0), px(-30.0))));
        assert_eq!(t.grid().display_offset(), 0);
    }

    #[::core::prelude::v1::test]
    fn zoeken() {
        let mut t = term(&(0..20).map(|i| format!("regel {i} (a.b)\r\n")).collect::<String>(), 20);
        let gekozen = |t: &Term<Proxy>| t.selection_to_string().unwrap_or_default();
        let plek = |t: &Term<Proxy>| t.selection.as_ref().unwrap().to_range(t).unwrap().start.line.0;
        assert!(!zoek_in(&mut t, "REGEL", None) && zoek_in(&mut t, "regel 1", None));
        assert_eq!((gekozen(&t).as_str(), plek(&t)), ("regel 1", 3)); // regel 19
        assert!(zoek_in(&mut t, "regel 1", Some(Direction::Left)));
        assert_eq!(plek(&t), 2);
        assert!(zoek_in(&mut t, "regel 1", Some(Direction::Right)));
        assert_eq!(plek(&t), 3);
        // Leestekens zijn gewoon tekst, en wat weggescrold is komt in beeld.
        assert!(zoek_in(&mut t, "3 (a.b)", None) && zoek_in(&mut t, "3 (a.b)", Some(Direction::Left)));
        assert_eq!(plek(&t), 3 - 16);
        assert_eq!(t.grid().display_offset(), 13);
        assert!(!zoek_in(&mut t, "axb", None) && t.selection.is_none());
        assert!(!zoek_in(&mut t, "", None));
    }

    #[::core::prelude::v1::test]
    fn wanneer_een_terminal_blijft_staan() {
        let (kort, lang) = (Duration::from_millis(300), Duration::from_secs(60));
        // Niet gevonden, en een crash na een uur.
        assert!(blijft_staan("claude", 127, kort, false));
        assert!(blijft_staan("claude", 1, lang, true));
        // Meteen weg zonder dat ik iets deed, ook als het netjes lijkt.
        assert!(blijft_staan("claude", 0, kort, false));
        assert!(blijft_staan("", 0, kort, false));
        // Zelf afgesloten.
        assert!(!blijft_staan("claude", 0, lang, true));
        assert!(!blijft_staan("claude", 130, lang, true));
        assert!(!blijft_staan("", 1, lang, true));
        assert!(!blijft_staan("", 1, kort, true));
    }

    #[::core::prelude::v1::test]
    fn klembord_alleen_schrijven() {
        let (tx, rx) = flume::unbounded();
        let mut term = Term::new(config(), &Grid { cols: 20, rows: 5 }, Proxy::new(tx));
        Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut term, b"\x1b]52;c;aGFsbG8=\x07\x1b]52;c;?\x07");
        let events: Vec<_> = rx.try_iter().collect();
        assert!(matches!(&events[..], [TermEvent::ClipboardStore(ClipboardType::Clipboard, tekst)] if tekst == "hallo"));
    }
}
