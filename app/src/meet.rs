use std::{
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::{Duration, Instant, SystemTime},
};

use gpui_kit::*;
use objc2::{msg_send, rc::Retained, runtime::AnyObject};

use crate::opslag::slot;
use crate::terminal::TerminalView;
use crate::venster::Jera;

const BEELD: Duration = Duration::from_micros(8333);

static VOORAAN: AtomicBool = AtomicBool::new(false);
static GETEKEND: Mutex<Option<(Instant, Bounds<Pixels>)>> = Mutex::new(None);
static BEELDEN: AtomicUsize = AtomicUsize::new(0);
static DUREN: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
static GIT: Mutex<Vec<Duration>> = Mutex::new(Vec::new());
static TAB: AtomicUsize = AtomicUsize::new(0);

pub fn aan() -> bool {
    std::env::var_os("JERA_MEET").is_some()
}

pub fn vooraan() -> bool {
    VOORAAN.load(Ordering::Relaxed)
}

pub fn getekend(cursor: Option<Bounds<Pixels>>) {
    BEELDEN.fetch_add(1, Ordering::Relaxed);
    if let Some(cursor) = cursor {
        *slot(&GETEKEND) = Some((Instant::now(), cursor));
    }
}

pub fn git_gelezen(duur: Duration) {
    slot(&GIT).push(duur);
}

fn uit(naam: &str, waarde: f64) {
    println!("meet {naam} {waarde:.1}");
}

fn ms(duur: Duration) -> f64 {
    duur.as_secs_f64() * 1000.0
}

fn grens(mut duren: Vec<Duration>, deel: f64) -> f64 {
    duren.sort();
    let plek = ((duren.len() as f64 * deel) as usize).min(duren.len().saturating_sub(1));
    duren.get(plek).copied().map_or(f64::NAN, ms)
}

fn verbruik() -> libc::rusage_info_v4 {
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        libc::proc_pid_rusage(std::process::id() as i32, libc::RUSAGE_INFO_V4, (&raw mut info).cast());
        info
    }
}

fn geheugen() -> f64 {
    verbruik().ri_phys_footprint as f64 / 1e6
}

fn rekentijd() -> Duration {
    [libc::RUSAGE_SELF, libc::RUSAGE_CHILDREN]
        .into_iter()
        .map(|wie| {
            let r = unsafe {
                let mut r: libc::rusage = std::mem::zeroed();
                libc::getrusage(wie, &mut r);
                r
            };
            [r.ru_utime, r.ru_stime].iter().map(|t| Duration::new(t.tv_sec as u64, t.tv_usec as u32 * 1000)).sum::<Duration>()
        })
        .sum()
}

pub fn wakker(aan: Option<Retained<AnyObject>>) -> Option<Retained<AnyObject>> {
    use objc2_foundation::NSString;
    unsafe {
        let info: Retained<AnyObject> = msg_send![objc2::class!(NSProcessInfo), processInfo];
        if let Some(aan) = aan {
            let _: () = msg_send![&*info, endActivity: &*aan];
            return None;
        }
        const LATENCY_CRITICAL_USER_INITIATED: u64 = 0xFF_00FF_FFFF;
        Some(msg_send![&*info, beginActivityWithOptions: LATENCY_CRITICAL_USER_INITIATED, reason: &*NSString::from_str("meten")])
    }
}

fn teken(cx: &mut AsyncWindowContext) -> Duration {
    cx.update(|window, cx| {
        let begin = Instant::now();
        window.draw(cx).clear(cx);
        begin.elapsed()
    })
    .unwrap_or_default()
}

async fn slaap(duur: Duration, cx: &AsyncWindowContext) {
    cx.background_executor().timer(duur).await;
}

async fn wacht_op(naam: &str, tot: Duration, cx: &AsyncWindowContext, mut klaar: impl FnMut() -> bool) -> Duration {
    let begin = Instant::now();
    while !klaar() {
        if begin.elapsed() > tot {
            eprintln!("meet: {naam} kwam niet");
            break;
        }
        slaap(Duration::from_millis(1), cx).await;
    }
    begin.elapsed()
}

struct Meting {
    jera: WeakEntity<Jera>,
    map: PathBuf,
    terminals: Vec<Vec<Entity<TerminalView>>>,
    wakker: Option<Retained<AnyObject>>,
}

impl Meting {
    fn stap(&self, stap: &str, cx: &mut AsyncWindowContext) {
        if let Some(tab) = stap.strip_prefix("tab ").and_then(|n| n.parse().ok()) {
            TAB.store(tab, Ordering::Relaxed);
        }
        let _ = self.jera.update_in(cx, |jera, window, cx| jera.test_stap(stap, window, cx));
    }

    fn typ(&self, tab: usize, sessie: usize, tekst: &str, cx: &mut AsyncWindowContext) {
        let bytes = tekst.as_bytes().to_vec();
        let _ = cx.update(|_, cx| self.terminals[tab][sessie].read(cx).write(bytes));
    }

    fn merk(&self, naam: &str) -> (String, PathBuf) {
        let pad = self.map.join(naam);
        (format!("touch '{}'\r", pad.display()), pad)
    }

    async fn toets(&self, cx: &mut AsyncWindowContext) -> Duration {
        let voor = slot(&GETEKEND).map(|(_, plek)| plek);
        let begin = Instant::now();
        let _ = cx.update(|window, cx| {
            let toets = Keystroke { key: "a".into(), key_char: Some("a".into()), ..Keystroke::default() };
            window.dispatch_keystroke(toets, cx)
        });
        wacht_op("de toets", Duration::from_secs(3), cx, || slot(&GETEKEND).is_some_and(|(_, plek)| Some(plek) != voor)).await;
        slot(&GETEKEND).map_or(Duration::from_secs(3), |(toen, _)| toen.saturating_duration_since(begin))
    }

    async fn open_map(&self, map: &str, cx: &mut AsyncWindowContext) -> Duration {
        let regels = |cx: &mut AsyncWindowContext| self.jera.update(cx, |jera, _| jera.meet_boom()).unwrap_or_default();
        let voor = regels(cx);
        let begin = Instant::now();
        self.stap(&format!("klik {map}"), cx);
        while regels(cx) == voor && begin.elapsed() < Duration::from_secs(3) {
            slaap(Duration::from_millis(1), cx).await;
        }
        teken(cx);
        begin.elapsed()
    }

    async fn belasting(&self, naam: &str, cx: &mut AsyncWindowContext) {
        let beelden = BEELDEN.load(Ordering::Relaxed);
        let (begin, rekentijd_voor, gewekt) = (Instant::now(), rekentijd(), verbruik().ri_interrupt_wkups);
        slaap(Duration::from_secs(10), cx).await;
        uit(naam, (rekentijd() - rekentijd_voor).as_secs_f64() / begin.elapsed().as_secs_f64() * 100.0);
        uit(&format!("{naam}_gewekt"), (verbruik().ri_interrupt_wkups - gewekt) as f64 / begin.elapsed().as_secs_f64());
        uit(&format!("{naam}_beelden"), (BEELDEN.load(Ordering::Relaxed) - beelden) as f64 / begin.elapsed().as_secs_f64());
    }

    async fn draai(mut self, cx: &mut AsyncWindowContext) {
        slaap(Duration::from_secs(6), cx).await;
        wacht_op("git", Duration::from_secs(30), cx, || slot(&GIT).len() >= self.terminals.len()).await;
        uit("git_eerste_keer", slot(&GIT).iter().max().copied().map_or(f64::NAN, ms));
        uit("geheugen_start", geheugen());

        self.belasting("rust_voor", cx).await;

        self.stap("kies 0", cx);
        self.typ(0, 0, "werk 13\r", cx);
        slaap(Duration::from_secs(2), cx).await;
        self.belasting("bezig", cx).await;

        self.stap("kies 2", cx);
        self.typ(0, 2, "cat > /dev/null\r", cx);
        let druk = [(0, 3), (1, 2), (2, 2), (3, 2), (4, 2)];
        for (tab, sessie) in druk {
            self.typ(tab, sessie, &format!("perl -e '$|=1; open F, \"{}/log\"; read F, $d, 20000; while (1) {{ print $d; select undef, undef, undef, .05 }}'\r", self.map.display()), cx);
        }
        slaap(Duration::from_secs(1), cx).await;
        let beelden = BEELDEN.load(Ordering::Relaxed);
        let (begin, rekentijd_voor) = (Instant::now(), rekentijd());
        let mut duren = Vec::new();
        for _ in 0..60 {
            duren.push(self.toets(cx).await);
            slaap(Duration::from_millis(50), cx).await;
        }
        uit("typen", grens(duren.clone(), 0.5));
        uit("typen_p95", grens(duren, 0.95));
        uit("typen_belasting", (rekentijd() - rekentijd_voor).as_secs_f64() / begin.elapsed().as_secs_f64() * 100.0);
        uit("typen_beelden", (BEELDEN.load(Ordering::Relaxed) - beelden) as f64 / begin.elapsed().as_secs_f64());
        for (tab, sessie) in druk.into_iter().chain([(0, 2)]) {
            self.typ(tab, sessie, "\x03", cx);
        }

        slaap(Duration::from_secs(1), cx).await;
        for (naam, aantal) in [("kies", self.terminals[0].len()), ("tab", self.terminals.len())] {
            let mut duren = Vec::new();
            for i in 1..=30 {
                let begin = Instant::now();
                self.stap(&format!("{naam} {}", i % aantal), cx);
                teken(cx);
                duren.push(begin.elapsed());
                slaap(BEELD * 2, cx).await;
            }
            uit(&format!("wissel_{naam}"), grens(duren, 0.95));
        }

        self.stap("tab 0", cx);
        teken(cx);
        let gelezen = slot(&GIT).len();
        let begin = Instant::now();
        self.stap("git", cx);
        teken(cx);
        uit("git_openen", ms(begin.elapsed()));
        wacht_op("git opnieuw", Duration::from_secs(20), cx, || slot(&GIT).len() > gelezen).await;
        uit("git_lezen", slot(&GIT)[gelezen..].iter().max().copied().map_or(f64::NAN, ms));
        let duren = (0..120)
            .map(|i| {
                let y = if i < 80 { -300.0 } else { 300.0 };
                self.scrol(point(px(1150.0), px(400.0)), y, cx)
            })
            .collect();
        uit("git_scrollen", grens(duren, 0.95));
        self.stap("git", cx);

        self.stap("bestanden", cx);
        self.open_map("src", cx).await;
        let mut duren = Vec::new();
        for i in 0..10 {
            duren.push(self.open_map(&format!("src/deel{i:03}"), cx).await);
        }
        uit("map_openen", grens(duren, 0.95));
        self.stap("sessies", cx);

        for (naam, bestand) in [("venster", "klein.md"), ("markdown", "groot.md"), ("json", "groot.json"), ("tabel", "groot.csv")] {
            let pad = self.map.join(bestand);
            let begin = Instant::now();
            let _ = cx.update(|_, cx| crate::documenten::open(&pad, cx));
            while !cx.update(|_, cx| crate::documenten::meet_beeld(cx)).unwrap_or(true) && begin.elapsed() < Duration::from_secs(20) {
                slaap(Duration::from_millis(1), cx).await;
            }
            uit(&format!("open_{naam}"), ms(begin.elapsed()));
            slaap(Duration::from_millis(300), cx).await;
        }
        let _ = cx.update(|_, cx| crate::documenten::meet_sluit(cx));

        self.stap("tab 1", cx);
        self.stap("kies 3", cx);
        let (merk, pad) = self.merk("gevuld");
        self.typ(1, 3, &format!("cat '{}/log'\r{merk}", self.map.display()), cx);
        wacht_op("de log", Duration::from_secs(20), cx, || pad.exists()).await;
        slaap(Duration::from_millis(300), cx).await;
        let mut duren = Vec::new();
        for i in 0..240 {
            let y = if i < 160 { 700.0 } else { -500.0 };
            duren.push(self.scrol(point(px(600.0), px(400.0)), y, cx));
            slaap(Duration::from_millis(2), cx).await;
        }
        uit("scrollen", grens(duren, 0.95));

        let (merk, pad) = self.merk("klaar");
        self.typ(1, 3, &format!("yes 'een regel uit een log van een build' | head -c 100000000\r{merk}"), cx);
        uit("uitvoer_100mb", ms(wacht_op("100 MB", Duration::from_secs(60), cx, || pad.exists()).await));
        slaap(Duration::from_secs(1), cx).await;
        uit("geheugen_100mb", geheugen());

        self.typ(1, 3, "yes\r", cx);
        slaap(Duration::from_millis(500), cx).await;
        slot(&DUREN).clear();
        let beelden = BEELDEN.load(Ordering::Relaxed);
        let begin = Instant::now();
        slaap(Duration::from_secs(3), cx).await;
        uit("stroom_beelden", (BEELDEN.load(Ordering::Relaxed) - beelden) as f64 / begin.elapsed().as_secs_f64());
        slot(&DUREN).push(teken(cx));
        uit("stroom", grens(std::mem::take(&mut *slot(&DUREN)), 0.95));
        let (merk, pad) = self.merk("gestopt");
        self.typ(1, 3, "\x03", cx);
        self.typ(1, 3, &merk, cx);
        uit("stroom_stop", ms(wacht_op("Ctrl-C", Duration::from_secs(10), cx, || pad.exists()).await));

        wakker(self.wakker.take());
        VOORAAN.store(false, Ordering::Relaxed);
        self.stap("achter", cx);
        self.belasting("rust_achter", cx).await;
        println!("meet klaar 1");
        println!("meet sluiten_begin {}", SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(f64::NAN, |t| t.as_secs_f64()));
        let _ = cx.update(|_, cx| crate::venster::stop_echt(cx));
    }

    fn scrol(&self, position: Point<Pixels>, y: f32, cx: &mut AsyncWindowContext) -> Duration {
        let begin = Instant::now();
        let _ = cx.update(|window, cx| {
            let delta = ScrollDelta::Pixels(point(px(0.0), px(y)));
            window.dispatch_event(PlatformInput::Scroll(ScrollEvent { position, delta, ..Default::default() }), cx);
        });
        teken(cx);
        begin.elapsed()
    }
}

pub fn start(window: &mut Window, cx: &mut Context<Jera>) {
    let Some(map) = std::env::var_os("JERA_MEET").map(PathBuf::from) else { return };
    let begonnen = crate::claude::proces(std::process::id()).map(|p| Duration::new(p.start.0, p.start.1 as u32 * 1000));
    VOORAAN.store(true, Ordering::Relaxed);
    let (vuil, wekker) = flume::bounded::<()>(1);
    let stuur = vuil.clone();
    cx.observe_self(move |_, _| { let _ = stuur.try_send(()); }).detach();
    let _ = vuil.try_send(());
    let jera = cx.weak_entity();
    cx.spawn_in(window, async move |_, cx| {
        while wekker.recv_async().await.is_ok() {
            if cx.update(|window, _| window.is_visible()).unwrap_or(false) {
                let toen = BEELDEN.load(Ordering::Relaxed);
                slaap(BEELD * 4, cx).await;
                if BEELDEN.load(Ordering::Relaxed) != toen {
                    continue;
                }
            }
            let duur = teken(cx);
            slot(&DUREN).push(duur);
            slaap(BEELD.saturating_sub(duur), cx).await;
        }
    })
    .detach();
    cx.spawn_in(window, async move |_, cx| {
        let sinds_start = || begonnen.and_then(|b| SystemTime::now().duration_since(SystemTime::UNIX_EPOCH + b).ok()).map_or(f64::NAN, ms);
        wacht_op("het eerste beeld", Duration::from_secs(20), cx, || slot(&GETEKEND).is_some()).await;
        uit("start", sinds_start());
        println!("meet zichtbaar {}", u8::from(cx.update(|window, _| window.is_visible()).unwrap_or(false)));
        let mut meting = Meting { jera, map, terminals: Vec::new(), wakker: wakker(None) };
        meting.stap("voor", cx);
        for tab in 0..5 {
            meting.stap(&format!("tab {tab}"), cx);
            let mut rij = Vec::new();
            for sessie in 0..4 {
                meting.stap(&format!("kies {sessie}"), cx);
                let terminal = meting.jera.update(cx, |jera, _| jera.gekozen_terminal().cloned()).ok().flatten();
                let Some(terminal) = terminal else { continue };
                let vuil = vuil.clone();
                let _ = cx.update(|_, cx| {
                    cx.observe(&terminal, move |_, _| if TAB.load(Ordering::Relaxed) == tab { let _ = vuil.try_send(()); }).detach()
                });
                rij.push(terminal);
            }
            meting.terminals.push(rij);
        }
        if meting.terminals.iter().any(|rij| rij.len() < 4) {
            eprintln!("meet: verwacht vijf tabs met elk vier sessies");
            std::process::exit(1);
        }
        meting.stap("tab 0", cx);
        meting.stap("kies 2", cx);
        meting.toets(cx).await;
        uit("start_typen", sinds_start());
        meting.typ(0, 2, "\x15", cx);
        meting.draai(cx).await;
    })
    .detach();
}
