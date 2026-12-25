//! Eén terminal: `alacritty_terminal` als kern, zelf getekend in GPUI.
//! Met de kleuren en maten van het design system.

use std::{
    borrow::Cow,
    collections::HashMap,
    fs::File,
    io::{self, Read},
    os::fd::AsRawFd,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use alacritty_terminal::{
    event::{Event as TermEvent, EventListener, OnResize, WindowSize},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Column, Line, Point as CellPoint, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config, Term, TermMode, cell::Flags, color::Colors},
    tty,
    vte::{
        self,
        ansi::{Color, CursorShape, NamedColor, Processor, Rgb},
    },
};
use gpui_kit::{prelude::FluentBuilder, *};

use crate::osc7501::{self, Bericht, Zoeker};
use crate::status::Gelezen;
use crate::thema::{self, Thema};

#[derive(Clone)]
struct Proxy(flume::Sender<TermEvent>);

impl EventListener for Proxy {
    fn send_event(&self, event: TermEvent) {
        let _ = self.0.send(event);
    }
}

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
}

/// Zo lang moet een nieuwe maat gelijk blijven voordat het programma hem krijgt.
/// Bij elke nieuwe maat tekent Claude Code alles opnieuw; tijdens slepen zou dat
/// tientallen keren gebeuren, en de tussenversies blijven dan in beeld staan.
const RUST_NA_SLEPEN: Duration = Duration::from_millis(150);

/// Zo lang staat de cursor aan, en zo lang uit.
const KNIPPER: Duration = Duration::from_millis(500);

/// Staat de muis tijdens slepen boven of onder het raster, dan scrolt de terminal zo vaak.
const ROL_TIK: Duration = Duration::from_millis(50);

/// Zoveel regels scrolt een tik hoogstens, hoe ver de muis ook van het raster staat.
const ROL_MAX: usize = 10;

pub enum TerminalEvent {
    /// Het programma heeft een andere titel gezet.
    Titel,
    /// Het programma in de terminal is gestopt.
    Gestopt,
}

/// Iets in de terminal dat met ⌘-klik opent.
#[derive(Clone, PartialEq, Debug)]
enum Doel {
    Url(String),
    Pad(PathBuf),
}

#[derive(Clone, PartialEq)]
struct Link {
    start: CellPoint,
    end: CellPoint,
    doel: Doel,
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
    /// Het programma selecteert zelf (Codex, Gebo): het slepen gaat naar hem. De cel (kolom en
    /// regel in beeld, vanaf 0) die hij het laatst kreeg.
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
        let (events_tx, events_rx) = flume::unbounded();
        let proxy = Proxy(events_tx);
        let grid = Grid { cols: 100, rows: 30 };
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &grid, proxy.clone())));

        let kenmerk = crate::poorten::kenmerk(&dir);
        // Via de eigen shell, zodat `claude` hetzelfde doet als in de terminal.
        let options = tty::Options {
            shell: Some(tty::Shell::new("/bin/zsh".into(), shell_args(command))),
            working_directory: Some(dir.clone()),
            drain_on_exit: false,
            env: HashMap::from([
                ("TERM".into(), "xterm-256color".into()),
                ("COLORTERM".into(), "truecolor".into()),
                (crate::poorten::VARIABELE.into(), kenmerk.clone()),
            ]),
        };
        let size = WindowSize { num_lines: 30, num_cols: 100, cell_width: 8, cell_height: 16 };
        let gemeld: Arc<Mutex<Gemeld>> = Arc::default();
        // Start de terminal niet, dan staat de fout in deze terminal; de andere sessies draaien door.
        let (pty, pid) = match start(&options, size, term.clone(), proxy, gemeld.clone()) {
            Ok((pty, pid)) => (Some(pty), Some(pid)),
            Err(fout) => {
                let tekst = format!("{} {fout}\r\n", crate::taal::t("De terminal start niet:", "The terminal does not start:"));
                Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut *term.lock(), tekst.as_bytes());
                (None, None)
            }
        };

        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            while let Ok(event) = events_rx.recv_async().await {
                if this.update(cx, |view, cx| view.on_term_event(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();

        Self {
            dir,
            link: None,
            alles: false,
            metrics: Arc::default(),
            term,
            pty,
            focus: cx.focus_handle(),
            title: String::new(),
            pid,
            kenmerk,
            gemeld,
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
        }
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
        self.gemeld.lock().unwrap().stand
    }

    /// Het id van het gesprek waarin Gebo het laatst werkte.
    pub fn gesprek(&self) -> Option<String> {
        self.gemeld.lock().unwrap().gesprek.clone()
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
            TermEvent::Title(title) => {
                self.title = title;
                cx.emit(TerminalEvent::Titel);
            }
            TermEvent::ResetTitle => {
                self.title.clear();
                cx.emit(TerminalEvent::Titel);
            }
            TermEvent::Exit | TermEvent::ChildExit(_) => cx.emit(TerminalEvent::Gestopt),
            _ => {}
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        let mode = *self.term.lock().mode();
        let bytes = if key.modifiers.platform {
            if key.key == "c" {
                self.kies_alles();
                if let Some(text) = self.term.lock().selection_to_string() {
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                }
                cx.stop_propagation();
                return;
            }
            if key.key == "a" {
                self.alles = true;
                self.kies_alles();
                cx.notify();
                cx.stop_propagation();
                return;
            }
            if key.key == "k" {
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
                cx.stop_propagation();
                return;
            }
            if key.key != "v" {
                return;
            }
            let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                return;
            };
            if mode.contains(TermMode::BRACKETED_PASTE) {
                format!("\x1b[200~{text}\x1b[201~").into_bytes()
            } else {
                text.replace('\n', "\r").into_bytes()
            }
        } else {
            let Some(bytes) = key_bytes(key, mode) else {
                return;
            };
            bytes
        };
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
        cx.stop_propagation();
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
        let metrics = *self.metrics.lock().unwrap();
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
        let m = *self.metrics.lock().unwrap();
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
            match self.link_onder(event.position).map(|link| link.doel) {
                Some(Doel::Url(url)) => cx.open_url(&url),
                Some(Doel::Pad(pad)) => {
                    if !crate::documenten::open(&pad, cx) {
                        cx.open_with_system(&pad);
                    }
                }
                None => {}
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
        if vraagt_slepen(mode) && !event.modifiers.shift {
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
            if let Some(naar) = self.plek(event.position).filter(|naar| *naar != van && vraagt_slepen(mode)) {
                self.doorgegeven = Some(naar);
                self.write(sleep_bytes(mode, van, naar));
            }
            return;
        }
        if let Some((point, side)) = self.cell_at(event.position) {
            if let Some(selection) = self.term.lock().selection.as_mut() {
                selection.update(point, side);
            }
        }
        let m = *self.metrics.lock().unwrap();
        if !self.rolt && regels_per_tik(&m, self.term.lock().screen_lines(), event.position.y) != 0 {
            self.rolt = true;
            self._rol = cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
                loop {
                    cx.background_executor().timer(ROL_TIK).await;
                    let door = this.update(cx, |view, cx| {
                        let m = *view.metrics.lock().unwrap();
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
            if vraagt_slepen(mode) {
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
        let thema = thema::thema(window);
        self.thema = thema;
        let knippert = self.focus.is_focused(window) && window.is_window_active();
        if knippert != self.knippert {
            self.knippert = knippert;
            self.knipper(cx);
        }
        let cursor_aan = self.cursor_aan;
        self.kies_alles();
        self.link = if window.modifiers().platform { self.link_onder(window.mouse_position()) } else { None };
        let link = self.link.as_ref().map(|link| (link.start, link.end));
        let term = self.term.clone();
        let pty = self.pty.clone();
        let metrics = self.metrics.clone();
        let slepen = self.slepen.then(|| cx.weak_entity());
        div()
            .size_full()
            .bg(rgb(thema.bg))
            .key_context("Terminal")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .on_scroll(cx.listener(Self::on_scroll))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_modifiers_changed(cx.listener(|_, _, _, cx| cx.notify()))
            .when(self.link.is_some(), |div| div.cursor_pointer())
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        paint(bounds, &term, pty.as_ref(), &metrics, thema, cursor_aan, link, window, cx);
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
            )
    }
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

/// Of het programma het slepen met de muis wil volgen: dan selecteert het zelf.
fn vraagt_slepen(mode: TermMode) -> bool {
    mode.intersects(TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION)
}

/// Eén muisbericht: `knop` ingedrukt of losgelaten op `cel` (vanaf 0, het bericht telt vanaf 1).
fn muis_bytes(mode: TermMode, knop: u8, cel: (usize, usize), los: bool) -> Vec<u8> {
    let (col, row) = (cel.0 + 1, cel.1 + 1);
    if mode.contains(TermMode::SGR_MOUSE) {
        return format!("\x1b[<{knop};{col};{row}{}", if los { 'm' } else { 'M' }).into_bytes();
    }
    // De oude vorm: elk getal plus 32 in één byte, een plek dus hoogstens 223. Loslaten is knop 3.
    let knop = if los { 3 } else { knop };
    vec![0x1b, b'[', b'M', 32 + knop, 32 + col.min(223) as u8, 32 + row.min(223) as u8]
}

/// Het slepen van `van` naar `naar`, met elke regel ertussen: Gebo en OpenCode scrollen pas mee
/// als de muis over de regels bij de rand kwam, en een snelle muis slaat die over.
fn sleep_bytes(mode: TermMode, van: (usize, usize), naar: (usize, usize)) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut row = van.1;
    loop {
        row = if row < naar.1 { row + 1 } else { row.saturating_sub(1).max(naar.1) };
        // Knop 32 is een beweging met de linkerknop ingedrukt.
        bytes.extend(muis_bytes(mode, 32, (naar.0, row), false));
        if row == naar.1 {
            return bytes;
        }
    }
}

/// Wat het wieltje stuurt, `aantal` regels omhoog of omlaag met de muis boven `cel` (kolom en
/// regel in beeld, vanaf 0): de bytes voor het programma, of niets als de eigen geschiedenis
/// moet scrollen. Volgens xterm (ctlseqs, "Mouse Tracking" en "Alternate Scroll Mode").
fn wiel_bytes(mode: TermMode, omhoog: bool, aantal: usize, cel: (usize, usize)) -> Option<Vec<u8>> {
    if mode.intersects(TermMode::MOUSE_MODE) {
        // Het programma vraagt zelf om de muis (Codex): het wieltje gaat als knop 64 of 65 naar hem.
        return Some(muis_bytes(mode, if omhoog { 64 } else { 65 }, cel, false).repeat(aantal));
    }
    if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
        // Een volledig scherm zonder muis (less, Antigravity): het wieltje wordt pijltjes,
        // dezelfde als de toetsen.
        let prefix = if mode.contains(TermMode::APP_CURSOR) { "\x1bO" } else { "\x1b[" };
        let pijl = format!("{prefix}{}", if omhoog { 'A' } else { 'B' });
        return Some(pijl.repeat(aantal).into_bytes());
    }
    None
}

/// Wat zsh meekrijgt. Een gewoon commando dat als laatste staat, voert zsh uit in plaats van
/// zichzelf: het programma heeft dan het pid van de shell. Alleen met een functie `claude` in
/// `.zshrc` bleef de shell de ouder. Met een regel erna blijft hij dat altijd; daar zoeken
/// `status.rs` en `poorten.rs` het sessiebestand op. Zonder commando is de terminal de shell zelf.
fn shell_args(command: &str) -> Vec<String> {
    if command.is_empty() {
        return vec!["-il".into()];
    }
    vec!["-ilc".into(), format!("{command}\n:")]
}

/// De pty, met een eigen lezer. De rest doet de pty van `alacritty_terminal`.
struct Pty {
    pty: tty::Pty,
    lezer: Lezer,
    /// De shell is uit zichzelf gestopt.
    klaar: bool,
}

/// Zo lang krijgt een programma om zelf te stoppen; daarna krijgt het SIGKILL.
const STOPTIJD: Duration = Duration::from_secs(5);

/// Stopt de shell en het programma erin. `tty::Pty` stuurt SIGHUP en wacht op de shell, maar leest
/// de pty niet meer uit. macOS houdt een proces dat stopt vast tot zijn uitvoer gelezen is, dus dan
/// blijven ze allebei hangen. Daarom leest Jera door tot ze weg zijn. Dit draait op de draad van de lezer.
impl Drop for Pty {
    fn drop(&mut self) {
        if self.klaar {
            return;
        }
        let shell = self.pty.child().id() as i32;
        let groep = unsafe { libc::tcgetpgrp(self.pty.file().as_raw_fd()) };
        unsafe { libc::kill(shell, libc::SIGHUP) };
        let begin = Instant::now();
        let mut gedwongen = false;
        let mut buf = [0u8; 4096];
        loop {
            // Dicht: de shell heeft de pty losgelaten.
            let dicht = loop {
                match self.lezer.bestand.read(&mut buf) {
                    Ok(0) => break true,
                    Ok(_) => {}
                    Err(fout) if fout.kind() == io::ErrorKind::Interrupted => {}
                    Err(fout) => break fout.kind() != io::ErrorKind::WouldBlock,
                }
                if begin.elapsed() > STOPTIJD * 2 {
                    break false;
                }
            };
            let weg = groep <= 0 || unsafe { libc::kill(-groep, 0) } != 0;
            if (dicht && weg) || begin.elapsed() > STOPTIJD * 2 {
                return;
            }
            if !gedwongen && begin.elapsed() > STOPTIJD {
                gedwongen = true;
                unsafe {
                    if groep > 0 {
                        libc::kill(-groep, libc::SIGKILL);
                    }
                    libc::kill(shell, libc::SIGKILL);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Leest de uitvoer van het programma voor de terminal, en zoekt daarin de statuscode OSC 7501:
/// de stand bewaart hij in `gemeld`, de vraag of de terminal de code kent beantwoordt hij.
struct Lezer {
    /// Dezelfde pty, een tweede keer geopend.
    bestand: File,
    zoeker: Zoeker,
    gemeld: Arc<Mutex<Gemeld>>,
    proxy: Proxy,
}

impl Read for Lezer {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.bestand.read(buf)?;
        let (gemeld, proxy) = (&self.gemeld, &self.proxy);
        self.zoeker.voer(&buf[..n], |bericht| match bericht {
            Bericht::Vraag => proxy.send_event(TermEvent::PtyWrite(osc7501::ANTWOORD.into())),
            Bericht::Stand(stand) => gemeld.lock().unwrap().stand = stand,
            Bericht::Gesprek(id) => gemeld.lock().unwrap().gesprek = Some(id),
        });
        Ok(n)
    }
}

impl tty::EventedReadWrite for Pty {
    type Reader = Lezer;
    type Writer = File;

    unsafe fn register(&mut self, poll: &Arc<polling::Poller>, event: polling::Event, mode: polling::PollMode) -> io::Result<()> {
        unsafe { self.pty.register(poll, event, mode) }
    }

    fn reregister(&mut self, poll: &Arc<polling::Poller>, event: polling::Event, mode: polling::PollMode) -> io::Result<()> {
        self.pty.reregister(poll, event, mode)
    }

    fn deregister(&mut self, poll: &Arc<polling::Poller>) -> io::Result<()> {
        self.pty.deregister(poll)
    }

    fn reader(&mut self) -> &mut Lezer {
        &mut self.lezer
    }

    fn writer(&mut self) -> &mut File {
        self.pty.writer()
    }
}

impl tty::EventedPty for Pty {
    fn next_child_event(&mut self) -> Option<tty::ChildEvent> {
        let event = self.pty.next_child_event();
        self.klaar |= event.is_some();
        event
    }
}

impl OnResize for Pty {
    fn on_resize(&mut self, size: WindowSize) {
        self.pty.on_resize(size)
    }
}

/// Opent de pty met de shell en start de lus die hem leest. Geeft de zender en het pid van de shell.
fn start(
    options: &tty::Options,
    size: WindowSize,
    term: Arc<FairMutex<Term<Proxy>>>,
    proxy: Proxy,
    gemeld: Arc<Mutex<Gemeld>>,
) -> std::io::Result<(EventLoopSender, u32)> {
    let pty = tty::new(options, size, 0)?;
    let pid = pty.child().id();
    let lezer = Lezer { bestand: pty.file().try_clone()?, zoeker: Zoeker::default(), gemeld, proxy: proxy.clone() };
    let pty = Pty { pty, lezer, klaar: false };
    let event_loop = EventLoop::new(term, proxy, pty, false, false)?;
    let sender = event_loop.channel();
    event_loop.spawn();
    Ok((sender, pid))
}

/// Een rij tekens met dezelfde opmaak, die in één keer getekend wordt.
struct Batch {
    row: i32,
    col: usize,
    cells: usize,
    text: String,
    color: Rgba,
    bold: bool,
    italic: bool,
    underline: bool,
    wide: bool,
}

fn text_run(len: usize, color: Rgba, bold: bool, italic: bool, underline: bool) -> TextRun {
    TextRun {
        len,
        font: Font {
            weight: if bold { FontWeight::BOLD } else { FontWeight::NORMAL },
            style: if italic { FontStyle::Italic } else { FontStyle::Normal },
            ..font(thema::LETTER)
        },
        color: color.into(),
        background_color: None,
        underline: underline.then(|| UnderlineStyle {
            thickness: px(1.0),
            color: Some(color.into()),
            wavy: false,
        }),
        strikethrough: None,
    }
}

#[allow(clippy::too_many_arguments)]
fn paint(
    bounds: Bounds<Pixels>,
    term: &FairMutex<Term<Proxy>>,
    pty: Option<&EventLoopSender>,
    metrics: &Mutex<Metrics>,
    thema: &'static Thema,
    cursor_aan: bool,
    link: Option<(CellPoint, CellPoint)>,
    window: &mut Window,
    cx: &mut App,
) {
    let font_size = px(thema::TEKST);
    let pad_x = px(thema::TAB_PAD);
    let pad_y = px(thema::PAD);
    let default_fg = to_rgba(default_rgb(NamedColor::Foreground as usize, thema));

    // De breedte van een cel volgt uit de letter, de hoogte uit de regelhoogte.
    let sample = window.text_system().shape_line(
        "M".into(),
        font_size,
        &[text_run(1, default_fg, false, false, false)],
        None,
    );
    let cell_w = sample.width;
    let cell_h = (font_size * thema::TERMINAL_REGEL).round();

    let cols = (f32::from(bounds.size.width - pad_x * 2.0) / f32::from(cell_w)) as usize;
    let rows = (f32::from(bounds.size.height - pad_y * 2.0) / f32::from(cell_h)) as usize;
    let (cols, rows) = (cols.max(2), rows.max(1));

    let origin = point(bounds.origin.x + pad_x, bounds.origin.y + pad_y);
    let mut term = term.lock();
    {
        let mut m = metrics.lock().unwrap();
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

    // Tijdens het wachten kan het oude raster breder zijn dan het vlak.
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        let content = term.renderable_content();
        let offset = content.display_offset as i32;
        let cell_origin =
            |row: i32, col: usize| point(origin.x + cell_w * col as f32, origin.y + cell_h * row as f32);

        let mut batches: Vec<Batch> = Vec::new();
        for indexed in content.display_iter {
            let cell = indexed.cell;
            let flags = cell.flags;
            if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let row = indexed.point.line.0 + offset;
            let col = indexed.point.column.0;
            let wide = flags.contains(Flags::WIDE_CHAR);
            let width = if wide { 2 } else { 1 };

            let mut fg = resolve(cell.fg, content.colors, thema);
            let mut bg = resolve(cell.bg, content.colors, thema);
            let inverse = flags.contains(Flags::INVERSE);
            if inverse {
                std::mem::swap(&mut fg, &mut bg);
            }
            if flags.contains(Flags::DIM) {
                fg.a = 0.6;
            }
            let selected = content.selection.is_some_and(|range| range.contains(indexed.point));
            if selected {
                bg = rgb(thema.line_strong);
            }
            if selected || inverse || cell.bg != Color::Named(NamedColor::Background) {
                let size = size(cell_w * width as f32, cell_h);
                window.paint_quad(fill(Bounds::new(cell_origin(row, col), size), bg));
            }
            if cell.c == ' ' || flags.contains(Flags::HIDDEN) {
                continue;
            }

            let bold = flags.contains(Flags::BOLD);
            let italic = flags.contains(Flags::ITALIC);
            let underline = flags.intersects(Flags::ALL_UNDERLINES)
                || link.is_some_and(|(start, end)| start <= indexed.point && indexed.point <= end);
            match batches.last_mut() {
                Some(last)
                    if !wide
                        && !last.wide
                        && last.row == row
                        && last.col + last.cells == col
                        && last.color == fg
                        && (last.bold, last.italic, last.underline) == (bold, italic, underline) =>
                {
                    last.text.push(cell.c);
                    last.cells += 1;
                }
                _ => batches.push(Batch {
                    row,
                    col,
                    cells: width,
                    text: cell.c.to_string(),
                    color: fg,
                    bold,
                    italic,
                    underline,
                    wide,
                }),
            }
        }

        for batch in batches {
            let run = text_run(batch.text.len(), batch.color, batch.bold, batch.italic, batch.underline);
            // Elk teken krijgt precies één cel, ook als het uit een ander lettertype komt.
            let force_width = (!batch.wide).then_some(cell_w);
            let line = window.text_system().shape_line(batch.text.into(), font_size, &[run], force_width);
            let _ = line.paint(cell_origin(batch.row, batch.col), cell_h, TextAlign::Left, None, window, cx);
        }

        if cursor_aan && content.cursor.shape != CursorShape::Hidden {
            let origin = cell_origin(content.cursor.point.line.0 + offset, content.cursor.point.column.0);
            let color = Rgba { a: 0.5, ..default_fg };
            window.paint_quad(fill(Bounds::new(origin, size(cell_w, cell_h)), color));
        }
    });
}

/// De link op een plek: een url, of een pad dat bestaat. Een pad of url kan over
/// meer regels doorlopen.
fn link_at(term: &Term<Proxy>, point: CellPoint, dir: &Path) -> Option<Link> {
    let grid = term.grid();
    let last = grid.last_column();
    let doorlopend = |line: i32| grid[Line(line)][last].flags.contains(Flags::WRAPLINE);
    let mut first = point.line.0;
    while first > grid.topmost_line().0 && doorlopend(first - 1) {
        first -= 1;
    }
    let mut end = point.line.0;
    while end < grid.bottommost_line().0 && doorlopend(end) {
        end += 1;
    }

    let mut cells: Vec<(char, CellPoint)> = Vec::new();
    for line in first..=end {
        for col in 0..grid.columns() {
            let cell = &grid[Line(line)][Column(col)];
            if !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                cells.push((cell.c, CellPoint::new(Line(line), Column(col))));
            }
        }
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
    let doel = if tekst.starts_with("https://") || tekst.starts_with("http://") {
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

fn resolve(color: Color, colors: &Colors, thema: &Thema) -> Rgba {
    to_rgba(match color {
        Color::Spec(rgb) => rgb,
        Color::Named(name) => colors[name].unwrap_or_else(|| default_rgb(name as usize, thema)),
        Color::Indexed(index) => {
            colors[index as usize].unwrap_or_else(|| default_rgb(index as usize, thema))
        }
    })
}

fn to_rgba(rgb: Rgb) -> Rgba {
    Rgba { r: rgb.r as f32 / 255.0, g: rgb.g as f32 / 255.0, b: rgb.b as f32 / 255.0, a: 1.0 }
}

/// De kleur bij een index als het programma die niet zelf heeft gezet.
/// 0-15 ANSI, 16-231 kleurkubus, 232-255 grijs, daarna de benoemde kleuren.
fn default_rgb(index: usize, thema: &Thema) -> Rgb {
    let hex = match index {
        0..=15 => thema.ansi[index],
        16..=231 => {
            let i = (index - 16) as u32;
            let level = |v: u32| if v == 0 { 0 } else { 55 + 40 * v };
            level(i / 36) << 16 | level(i / 6 % 6) << 8 | level(i % 6)
        }
        232..=255 => {
            let v = 8 + 10 * (index - 232) as u32;
            v << 16 | v << 8 | v
        }
        257 => thema.bg,
        259..=266 => thema.ansi[index - 259],
        _ => thema.ink,
    };
    Rgb { r: (hex >> 16) as u8, g: (hex >> 8) as u8, b: hex as u8 }
}

/// Zet een toets om naar de bytes die een terminal ervoor stuurt.
fn key_bytes(key: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let m = key.modifiers;
    let cursor = |letter: char| {
        let prefix = if mode.contains(TermMode::APP_CURSOR) { "\x1bO" } else { "\x1b[" };
        format!("{prefix}{letter}")
    };
    let text: String = match key.key.as_str() {
        "enter" if m.shift || m.alt => "\x1b\r".into(),
        "enter" => "\r".into(),
        "tab" if m.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "backspace" if m.alt => "\x1b\x7f".into(),
        "backspace" => "\x7f".into(),
        "escape" => "\x1b".into(),
        "left" if m.alt => "\x1bb".into(),
        "right" if m.alt => "\x1bf".into(),
        "up" => cursor('A'),
        "down" => cursor('B'),
        "right" => cursor('C'),
        "left" => cursor('D'),
        "home" => cursor('H'),
        "end" => cursor('F'),
        "pageup" => "\x1b[5~".into(),
        "pagedown" => "\x1b[6~".into(),
        "delete" => "\x1b[3~".into(),
        name if m.control && name.len() == 1 => {
            let byte = name.as_bytes()[0].to_ascii_lowercase();
            let code = match byte {
                b'a'..=b'z' => byte & 0x1f,
                b'[' => 0x1b,
                b'\\' => 0x1c,
                b']' => 0x1d,
                _ => return None,
            };
            (code as char).to_string()
        }
        "space" if m.control => "\0".into(),
        name if m.alt && name.len() == 1 => format!("\x1b{name}"),
        _ => key.key_char.clone()?,
    };
    Some(text.into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term(tekst: &str, cols: usize) -> Term<Proxy> {
        let (tx, _rx) = flume::unbounded();
        let mut term = Term::new(Config::default(), &Grid { cols, rows: 5 }, Proxy(tx));
        Processor::<vte::ansi::StdSyncHandler>::new().advance(&mut term, tekst.as_bytes());
        term
    }

    fn at(term: &Term<Proxy>, line: i32, col: usize) -> Option<Doel> {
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
    fn wieltje() {
        let muis = TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK | TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION;
        // Codex: SGR, met de plek vanaf 1, één bericht per regel.
        let sgr = muis | TermMode::SGR_MOUSE;
        assert_eq!(wiel_bytes(sgr, true, 2, (4, 9)), Some(b"\x1b[<64;5;10M\x1b[<64;5;10M".to_vec()));
        assert_eq!(wiel_bytes(sgr, false, 1, (0, 0)), Some(b"\x1b[<65;1;1M".to_vec()));
        // Alleen klikken melden is ook muis, ook in het gewone scherm.
        assert_eq!(wiel_bytes(TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE, true, 1, (0, 0)), Some(b"\x1b[<64;1;1M".to_vec()));
        // De oude vorm: knop en plek plus 32, de plek hoogstens 223.
        assert_eq!(wiel_bytes(muis, true, 1, (4, 9)), Some(vec![0x1b, b'[', b'M', 96, 37, 42]));
        assert_eq!(wiel_bytes(muis, false, 1, (300, 0)), Some(vec![0x1b, b'[', b'M', 97, 255, 33]));
        // Alt screen zonder muis: pijltjes, als de toetsen.
        let alt = TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL;
        assert_eq!(wiel_bytes(alt, true, 3, (0, 0)), Some(b"\x1b[A\x1b[A\x1b[A".to_vec()));
        assert_eq!(wiel_bytes(alt | TermMode::APP_CURSOR, false, 1, (0, 0)), Some(b"\x1bOB".to_vec()));
        // Alt screen met alternate scroll uit, en het gewone scherm (Claude Code): de eigen geschiedenis.
        assert_eq!(wiel_bytes(TermMode::ALT_SCREEN, true, 1, (0, 0)), None);
        assert_eq!(wiel_bytes(TermMode::default(), true, 1, (0, 0)), None);
        assert_eq!(wiel_bytes(*term("", 80).mode(), false, 1, (0, 0)), None);
    }

    #[::core::prelude::v1::test]
    fn slepen_naar_het_programma() {
        let sgr = TermMode::ALT_SCREEN | TermMode::MOUSE_DRAG | TermMode::SGR_MOUSE;
        assert!(vraagt_slepen(sgr));
        assert!(!vraagt_slepen(TermMode::ALT_SCREEN | TermMode::MOUSE_REPORT_CLICK));
        assert!(!vraagt_slepen(TermMode::default()));
        assert_eq!(muis_bytes(sgr, 0, (4, 9), false), b"\x1b[<0;5;10M");
        assert_eq!(muis_bytes(sgr, 0, (4, 9), true), b"\x1b[<0;5;10m");
        assert_eq!(muis_bytes(TermMode::MOUSE_DRAG, 0, (4, 9), true), vec![0x1b, b'[', b'M', 35, 37, 42]);
        // Elke regel ertussen, omlaag en omhoog; op dezelfde regel één bericht.
        assert_eq!(sleep_bytes(sgr, (0, 1), (4, 3)), b"\x1b[<32;5;3M\x1b[<32;5;4M");
        assert_eq!(sleep_bytes(sgr, (0, 2), (4, 0)), b"\x1b[<32;5;2M\x1b[<32;5;1M");
        assert_eq!(sleep_bytes(sgr, (0, 2), (4, 2)), b"\x1b[<32;5;3M");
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

    /// Zonder eigen `.zshrc` is `claude` een gewoon commando, zoals `sh` hier.
    #[::core::prelude::v1::test]
    fn shell_blijft_de_ouder() {
        let shell = std::process::Command::new("/bin/zsh")
            .args(shell_args("sh -c 'echo $PPID'"))
            .env("ZDOTDIR", "/var/empty")
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        let pid = shell.id().to_string();
        let uit = shell.wait_with_output().unwrap();
        assert_eq!(String::from_utf8_lossy(&uit.stdout).trim(), pid);
    }

    /// Start `commando` zoals een sessie, wacht tot het `klaar` toont, sluit het, en geeft hoe lang
    /// het duurde tot het programma weg was.
    fn sluit(commando: &str) -> Duration {
        let (tx, _rx) = flume::unbounded();
        let proxy = Proxy(tx);
        let grid = Grid { cols: 80, rows: 5 };
        let term = Arc::new(FairMutex::new(Term::new(Config::default(), &grid, proxy.clone())));
        let options = tty::Options {
            shell: Some(tty::Shell::new("/bin/zsh".into(), shell_args(commando))),
            env: HashMap::from([("ZDOTDIR".into(), "/var/empty".into())]),
            ..Default::default()
        };
        let size = WindowSize { num_lines: 5, num_cols: 80, cell_width: 8, cell_height: 16 };
        let (pty, shell) = start(&options, size, term.clone(), proxy, Arc::default()).unwrap();
        let begin = Instant::now();
        let kind = loop {
            assert!(begin.elapsed() < Duration::from_secs(10), "start niet: {commando}");
            std::thread::sleep(Duration::from_millis(50));
            let term = term.lock();
            let beeld: String = term.grid().display_iter().map(|cel| cel.c).collect();
            // Het programma toont `klaar <pid>.`
            if let Some((pid, _)) = beeld.split_once("klaar ").and_then(|(_, rest)| rest.split_once('.')) {
                break pid.parse::<i32>().unwrap();
            }
        };
        let begin = Instant::now();
        pty.send(Msg::Shutdown).unwrap();
        while [shell as i32, kind].iter().any(|pid| unsafe { libc::kill(*pid, 0) } == 0) {
            assert!(begin.elapsed() < STOPTIJD * 3, "draait nog: {commando}");
            std::thread::sleep(Duration::from_millis(50));
        }
        begin.elapsed()
    }

    #[::core::prelude::v1::test]
    fn sluiten_stopt_het_programma() {
        assert!(sluit(r#"sh -c 'echo "klaar $$."; exec sleep 300'"#) < STOPTIJD);
        // Schrijft nog bij het stoppen, meer dan er in de pty past.
        assert!(sluit(r#"perl -e '$|=1; $SIG{HUP}=sub{print "x" x 200000; exit}; print "klaar $$.\n"; sleep 1 while 1'"#) < STOPTIJD);
        // Luistert niet naar SIGHUP.
        assert!(sluit(r#"perl -e '$|=1; $SIG{HUP}="IGNORE"; print "klaar $$.\n"; sleep 1 while 1'"#) >= STOPTIJD);
    }
}
