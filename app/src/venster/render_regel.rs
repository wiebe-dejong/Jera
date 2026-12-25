//! De smalle regel boven de terminal: de services van het project bij Render, met rechts de knop git.
//! Ook het venster waarin iemand zijn API-sleutel invult. Het lezen doet `render.rs`.

use super::*;
use crate::crash;
use crate::render::{self, Fout, Regel, Render as Api, Service, Sleutel};

actions!(jera, [RenderSleutel]);

const KRUIS: &[u8] = include_bytes!("../../iconen/kruis.svg");

/// Zo vaak leest Jera de deploys van het project in beeld, en zo vaak zolang er een bezig is.
const DEPLOYS_ELKE: Duration = Duration::from_secs(60);
const BEZIG_ELKE: Duration = Duration::from_secs(10);
/// Zo vaak leest Jera welke services er zijn.
const SERVICES_ELKE: Duration = Duration::from_secs(300);
/// Na een fout wacht Jera steeds langer, tot dit.
const WACHT_MAX: Duration = Duration::from_secs(600);
/// Is een stand ouder dan dit, dan is hij niet meer zeker.
const VEROUDERD: Duration = Duration::from_secs(300);

/// Wat er van Render bekend is, en het venster voor de sleutel zolang dat openstaat.
pub(crate) struct RenderRegel {
    /// Leeg zonder sleutel: dan is er niets van Render te zien.
    api: Option<Api>,
    /// Er staat een sleutel in de sleutelhanger, ook als Render hem niet meer kent.
    bewaard: bool,
    adres: String,
    /// De hoofdmap van de tab in beeld.
    root: Option<PathBuf>,
    services: Vec<Service>,
    services_op: Option<Instant>,
    /// Per hoofdmap de regels, en wanneer ze gelezen zijn.
    regels: HashMap<PathBuf, (Vec<Regel>, Instant)>,
    /// Zoveel keer achter elkaar ging het lezen mis, en tot zolang wacht Jera daarna.
    fouten: u32,
    wacht_tot: Option<Instant>,
    /// De verouderde stand die al zo in beeld kwam: wanneer hij gelezen is.
    oud_getoond: Option<Instant>,
    /// Telt op bij een andere sleutel: een antwoord op de vorige telt niet meer.
    ronde: usize,
    vraag: Option<Vraag>,
}

/// Het venster voor de sleutel.
struct Vraag {
    /// Wat de focus had en die terugkrijgt.
    terug: Option<FocusHandle>,
    invoer: Entity<InputState>,
    fout: Option<String>,
    /// Render of de sleutelhanger is nu bezig met de sleutel.
    bezig: bool,
    _volg: Subscription,
}

/// Wat er gelezen is: de services als die aan de beurt waren, en de regels van het project.
type Gelezen = Result<(Option<Vec<Service>>, Vec<Regel>), Fout>;

impl RenderRegel {
    pub(super) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (dit, venster) = (cx.weak_entity(), window.window_handle());
        App::on_action(cx, move |_: &RenderSleutel, cx| {
            let dit = dit.clone();
            // Het venster zelf is nog bezig met de actie.
            cx.defer(move |cx| {
                let _ = venster.update(cx, |_, window, cx| dit.update(cx, |this, cx| this.vraag_sleutel(window, cx)));
            });
        });
        cx.spawn_in(window, async move |this, cx| {
            let sleutel = cx.background_executor().spawn(async { crash::veilig(render::lees_sleutel).flatten() }).await;
            if this.update(cx, |this, cx| if this.ronde == 0 { this.zet_sleutel(sleutel, cx) }).is_err() {
                return;
            }
            loop {
                let Ok(beurt) = this.update_in(cx, |this, window, cx| this.beurt(window, cx)) else { break };
                if let Some((ronde, api, root, services)) = beurt {
                    let gelezen = {
                        let root = root.clone();
                        let gelezen = cx.background_executor().spawn(async move { crash::veilig(|| lees(&api, &root, services)) }).await;
                        gelezen.unwrap_or_else(|| Err(Fout::Anders("panic".into())))
                    };
                    if this.update(cx, |this, cx| this.verwerk(ronde, root, gelezen, cx)).is_err() {
                        break;
                    }
                }
                cx.background_executor().timer(Duration::from_secs(1)).await;
            }
        })
        .detach();
        Self {
            api: None,
            bewaard: false,
            adres: render::ADRES.to_string(),
            root: None,
            services: Vec::new(),
            services_op: None,
            regels: HashMap::new(),
            fouten: 0,
            wacht_tot: None,
            oud_getoond: None,
            ronde: 0,
            vraag: None,
        }
    }

    fn zet_sleutel(&mut self, sleutel: Option<Sleutel>, cx: &mut Context<Self>) {
        self.bewaard = sleutel.is_some();
        self.zet_api(sleutel.map(|sleutel| Api::new(&self.adres, sleutel)), cx);
    }

    /// Begint opnieuw met lezen, of houdt ermee op.
    fn zet_api(&mut self, api: Option<Api>, cx: &mut Context<Self>) {
        self.api = api;
        self.ronde += 1;
        self.services.clear();
        self.services_op = None;
        self.regels.clear();
        self.fouten = 0;
        self.wacht_tot = None;
        cx.notify();
    }

    /// Wat er nu te lezen is, of niets. Zonder services: die zijn dan ook aan de beurt. Staat Jera
    /// niet vooraan, dan leest ze alleen wat ze nog nooit las.
    fn beurt(&mut self, window: &Window, cx: &mut Context<Self>) -> Option<(usize, Api, PathBuf, Option<Vec<Service>>)> {
        let (api, root) = (self.api.clone()?, self.root.clone()?);
        // Een stand die verouderd is, moet ook zo in beeld komen, één keer.
        if let Some((_, gelezen)) = self.regels.get(&root).filter(|(regels, gelezen)| !regels.is_empty() && gelezen.elapsed() > VEROUDERD) {
            if self.oud_getoond.replace(*gelezen) != Some(*gelezen) {
                cx.notify();
            }
        }
        if self.wacht_tot.is_some_and(|tot| Instant::now() < tot) {
            return None;
        }
        if let Some((regels, gelezen)) = self.regels.get(&root) {
            let elke = if regels.iter().any(|r| r.stand == render::Stand::Bezig) { BEZIG_ELKE } else { DEPLOYS_ELKE };
            if !window.is_window_active() || gelezen.elapsed() < elke {
                return None;
            }
        }
        let vers = self.services_op.is_some_and(|op| op.elapsed() < SERVICES_ELKE);
        Some((self.ronde, api, root, vers.then(|| self.services.clone())))
    }

    fn verwerk(&mut self, ronde: usize, root: PathBuf, gelezen: Gelezen, cx: &mut Context<Self>) {
        if ronde != self.ronde {
            return;
        }
        let fout = match gelezen {
            Ok((services, regels)) => {
                if let Some(services) = services {
                    self.services = services;
                    self.services_op = Some(Instant::now());
                }
                self.fouten = 0;
                self.wacht_tot = None;
                self.regels.insert(root, (regels, Instant::now()));
                cx.notify();
                return;
            }
            Err(fout) => fout,
        };
        self.fouten += 1;
        let wacht = match &fout {
            Fout::Geweigerd => {
                crate::logboek::noteer("render", "Render weigert de sleutel");
                self.zet_api(None, cx);
                return;
            }
            Fout::Rustig(wacht) => *wacht,
            Fout::Weg | Fout::Anders(_) => (Duration::from_secs(15) * 2u32.pow(self.fouten.min(7) - 1)).min(WACHT_MAX),
        };
        // Alleen de eerste van een rij: zonder internet gaat het steeds mis.
        if self.fouten == 1 {
            crate::logboek::noteer("render", &format!("{fout:?}"));
        }
        self.wacht_tot = Some(Instant::now() + wacht);
    }

    /// Opent het venster voor de sleutel.
    fn vraag_sleutel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.vraag.is_some() {
            return;
        }
        let terug = window.focused(cx);
        let invoer = cx.new(|cx| InputState::new(window, cx).masked(true));
        invoer.update(cx, |invoer, cx| invoer.focus(window, cx));
        let volg = cx.subscribe_in(&invoer, window, |this, _, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                this.bewaar(window, cx);
            }
        });
        self.vraag = Some(Vraag { terug, invoer, fout: None, bezig: false, _volg: volg });
        cx.notify();
    }

    fn sluit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(terug) = self.vraag.take().and_then(|vraag| vraag.terug) {
            window.focus(&terug, cx);
        }
        cx.notify();
    }

    fn zet_fout(&mut self, fout: String, cx: &mut Context<Self>) {
        if let Some(vraag) = &mut self.vraag {
            (vraag.fout, vraag.bezig) = (Some(fout), false);
        }
        cx.notify();
    }

    /// Vraagt Render of de sleutel klopt en bewaart hem dan.
    fn bewaar(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vraag) = self.vraag.as_mut().filter(|vraag| !vraag.bezig) else { return };
        let Some(sleutel) = Sleutel::uit(&vraag.invoer.read(cx).value()) else {
            return self.zet_fout(t("Dit is geen API-sleutel van Render.", "This is not a Render API key.").into(), cx);
        };
        (vraag.fout, vraag.bezig) = (None, true);
        cx.notify();
        let api = Api::new(&self.adres, sleutel.clone());
        let proef = move || {
            api.probeer().map_err(|fout| match fout {
                Fout::Geweigerd => t("Render kent deze sleutel niet.", "Render does not know this key.").to_string(),
                Fout::Rustig(_) => t("Render is te druk. Probeer het zo weer.", "Render is too busy. Try again soon.").to_string(),
                Fout::Weg | Fout::Anders(_) => {
                    crate::logboek::noteer("render", &format!("sleutel proberen: {fout:?}"));
                    t("Render is niet bereikbaar. Probeer het zo weer.", "Render cannot be reached. Try again soon.").to_string()
                }
            })
        };
        self.met_sleutelhanger(window, cx, proef, move || render::bewaar_sleutel(&sleutel).map(|_| Some(sleutel)));
    }

    fn verwijder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(vraag) = self.vraag.as_mut().filter(|vraag| !vraag.bezig) else { return };
        (vraag.fout, vraag.bezig) = (None, true);
        cx.notify();
        self.met_sleutelhanger(window, cx, || Ok(()), || render::vergeet_sleutel().map(|_| None));
    }

    /// Doet `proef` en dan `werk` op de achtergrond. Lukt het, dan geldt de sleutel die eruit komt en gaat
    /// het venster dicht. Ging het venster tijdens de proef dicht, dan gebeurt er niets.
    fn met_sleutelhanger(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        proef: impl FnOnce() -> Result<(), String> + Send + 'static,
        werk: impl FnOnce() -> Result<Option<Sleutel>, String> + Send + 'static,
    ) {
        // Elk venster heeft een eigen invoerveld: een venster dat later openging is een ander.
        let Some(dit) = self.vraag.as_ref().map(|vraag| vraag.invoer.entity_id()) else { return };
        let open = move |this: &Self| this.vraag.as_ref().is_some_and(|vraag| vraag.invoer.entity_id() == dit);
        cx.spawn_in(window, async move |this, cx| {
            let mislukt = || t("Dat ging mis. Probeer het opnieuw.", "Something went wrong. Try again.").to_string();
            let mut uit = cx.background_executor().spawn(async move { crash::veilig(proef) }).await.unwrap_or_else(|| Err(mislukt())).map(|_| None);
            if !this.update(cx, |this, _| open(this)).unwrap_or(false) {
                return;
            }
            if uit.is_ok() {
                uit = cx.background_executor().spawn(async move { crash::veilig(werk) }).await.unwrap_or_else(|| Err(mislukt()));
            }
            let _ = this.update_in(cx, |this, window, cx| match uit {
                Ok(sleutel) => {
                    // Wat in de sleutelhanger staat geldt, ook als het venster intussen dichtging.
                    this.zet_sleutel(sleutel, cx);
                    if open(this) {
                        this.sluit(window, cx);
                    }
                }
                Err(fout) if open(this) => this.zet_fout(fout, cx),
                Err(_) => {}
            });
        })
        .detach();
    }

    /// Voor de testhulp: lees een nagemaakte API op `adres`, buiten de sleutelhanger om.
    #[cfg(feature = "schermafdruk")]
    pub(super) fn test_adres(&mut self, adres: &str, sleutel: Option<&str>, cx: &mut Context<Self>) {
        self.adres = adres.to_string();
        self.zet_sleutel(sleutel.and_then(Sleutel::uit), cx);
    }

    /// Voor de testhulp: vul `tekst` in het venster in en bewaar, of verwijder met `weg` de sleutel.
    #[cfg(feature = "schermafdruk")]
    pub(super) fn test_sleutel(&mut self, tekst: &str, window: &mut Window, cx: &mut Context<Self>) {
        if tekst == "weg" {
            return self.verwijder(window, cx);
        }
        if let Some(vraag) = &self.vraag {
            vraag.invoer.update(cx, |invoer, cx| invoer.set_value(tekst.to_string(), window, cx));
        }
        self.bewaar(window, cx);
    }

    fn sleutel_vraag(&self, vraag: &Vraag, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let klik = |werk: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            cx.listener(move |this, _: &ClickEvent, window, cx| werk(this, window, cx))
        };
        let inhoud = div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .p(px(t::PAD))
            .child(t("API-sleutel", "API key"))
            .child(div().px(px(4.0)).border(px(t::LIJN)).border_color(rgb(th.line_strong)).child(Input::new(&vraag.invoer)))
            .children(vraag.fout.clone().map(|fout| div().whitespace_normal().text_color(rgb(th.bad)).child(fout)))
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                if e.keystroke.key == "escape" {
                    cx.stop_propagation();
                    this.sluit(window, cx);
                }
            }));
        let links = match self.bewaard {
            true => knop_vak(th).id("sleutel-weg").text_color(rgb(th.bad)).child(t("Verwijderen", "Remove")).on_click(klik(Self::verwijder)),
            false => knop_vak(th)
                .id("sleutel-maken")
                .child(t("Sleutel maken bij Render", "Create key at Render"))
                .on_click(|_, _, cx| cx.open_url(render::SLEUTELS)),
        };
        let bewaren = match vraag.bezig {
            true => knop_uit(th).id("sleutel-bewaren"),
            false => hoofdknop(th).id("sleutel-bewaren").on_click(klik(Self::bewaar)),
        };
        Dialoog::new("Render", cx.listener(|this, _: &MouseDownEvent, window, cx| this.sluit(window, cx)))
            .inhoud(inhoud)
            .knop(links)
            .knop(div().flex_1())
            .knop(knop_vak(th).id("sleutel-annuleren").child(t("Annuleren", "Cancel")).on_click(klik(Self::sluit)))
            .knop(bewaren.child(t("Opslaan", "Save")))
    }
}

/// Een service in de regel: zijn stand als icoon en zijn naam.
fn service_vak(regel: &Regel, oud: bool, th: &Thema) -> impl IntoElement + use<> {
    let stand = if oud { render::Stand::Onbekend } else { regel.stand };
    let id = SharedString::from(format!("render-{}", regel.id));
    let beeld = match stand {
        render::Stand::Live => icoon(Status::NetKlaar, id.clone(), th),
        render::Stand::Bezig => icoon(Status::Bezig, SharedString::from(format!("draai-{id}")), th),
        render::Stand::Mislukt => svg().data(KRUIS).flex_none().size(px(t::ICOON)).text_color(rgb(th.bad)).into_any_element(),
        render::Stand::Gepauzeerd | render::Stand::Onbekend => icoon(Status::Idle, id.clone(), th),
    };
    let mut tip: Vec<SharedString> = vec![stand.woord().into()];
    // Alleen bij live is dit vanzelf de commit van de laatste deploy.
    tip.extend(regel.live.as_ref().map(|(hash, bericht)| match stand {
        render::Stand::Live => format!("{hash} {bericht}").into(),
        _ => format!("live: {hash} {bericht}").into(),
    }));
    let opent = regel.opent.clone();
    div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .gap(px(GAP_KLEIN))
        .h_full()
        .px(px(t::PAD))
        .hover(|d| d.bg(rgb(th.sel)))
        .child(beeld)
        .child(div().font_weight(FontWeight::BOLD).child(regel.naam.clone()))
        .tooltip(move |_, cx| cx.new(|_| Tip(tip.clone())).into())
        .on_click(move |_, _, cx| cx.open_url(&opent))
}

/// Leest de regels van het project in `root`, en eerst de services als die er niet bij zitten.
fn lees(api: &Api, root: &Path, services: Option<Vec<Service>>) -> Gelezen {
    let (services, nieuw) = match services {
        Some(services) => (services, false),
        None => (api.services()?, true),
    };
    let mut regels = Vec::new();
    for service in render::van_project(root, &services) {
        match api.regel(&service) {
            Ok(regel) => regels.push(regel),
            // Intussen verwijderd bij Render.
            Err(Fout::Weg) => {}
            Err(fout) => return Err(fout),
        }
    }
    Ok((nieuw.then_some(services), regels))
}

impl Render for RenderRegel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let th = t::thema(window);
        let regels = self.root.as_ref().and_then(|root| self.regels.get(root));
        let services = regels.into_iter().flat_map(|(regels, gelezen)| {
            let oud = gelezen.elapsed() > VEROUDERD;
            regels.iter().map(move |regel| service_vak(regel, oud, th))
        });
        div()
            .id("services")
            .flex()
            .size_full()
            .overflow_x_scroll()
            .children(services)
            .children(self.vraag.as_ref().map(|vraag| self.sleutel_vraag(vraag, th, cx)))
    }
}

impl Jera {
    pub(super) fn render_regel(&self, th: &Thema, cx: &mut Context<Self>) -> impl IntoElement {
        let root = self.tabs.get(self.actief).map(|tab| tab.root.clone());
        self.render.update(cx, |render, _| render.root = root);
        div()
            .flex()
            .flex_none()
            .h(px(t::H_RENDER))
            .border_b(px(t::LIJN))
            .border_color(rgb(th.line))
            .child(div().flex_1().min_w_0().child(self.render.clone()))
            .child(lijn(th))
            .child(
                div()
                    .id("git")
                    .flex()
                    .flex_none()
                    .items_center()
                    .px(px(t::TAB_PAD))
                    .pt(px(t::STREEP))
                    .border_b(px(t::STREEP))
                    .border_color(transparent_black())
                    .text_color(rgb(th.mute))
                    .when(self.git_open, |d| d.text_color(rgb(th.ink)).border_color(rgb(th.accent)))
                    .when(!self.git_open, |d| d.hover(|d| d.text_color(rgb(th.ink))))
                    .child("git")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.git_open = !this.git_open;
                        cx.notify();
                    })),
            )
    }
}

/// De hoofdknop van een dialoog: vlak in `ink`, tekst in `bg`.
pub(super) fn hoofdknop(th: &Thema) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .h(px(t::H_KNOP))
        .px(px(8.0))
        .border(px(t::LIJN))
        .bg(rgb(th.ink))
        .border_color(rgb(th.ink))
        .text_color(rgb(th.bg))
        .font_weight(FontWeight::BOLD)
}

type Klik = Box<dyn Fn(&MouseDownEvent, &mut Window, &mut App)>;

/// Een dialoog midden in het venster, met de vorm van `sluit_vraag`. Een klik ernaast sluit hem.
#[derive(IntoElement)]
pub(super) struct Dialoog {
    kop: SharedString,
    sluit: Klik,
    inhoud: Vec<AnyElement>,
    knoppen: Vec<AnyElement>,
}

impl Dialoog {
    pub(super) fn new(kop: &'static str, sluit: impl Fn(&MouseDownEvent, &mut Window, &mut App) + 'static) -> Self {
        Self { kop: kop.into(), sluit: Box::new(sluit), inhoud: Vec::new(), knoppen: Vec::new() }
    }

    pub(super) fn inhoud(mut self, inhoud: impl IntoElement) -> Self {
        self.inhoud.push(inhoud.into_any_element());
        self
    }

    pub(super) fn knop(mut self, knop: impl IntoElement) -> Self {
        self.knoppen.push(knop.into_any_element());
        self
    }
}

impl RenderOnce for Dialoog {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let (th, maat) = (t::thema(window), window.viewport_size());
        let vak = div()
            .flex()
            .flex_col()
            .w(px(420.0))
            .bg(rgb(th.bg))
            .border(px(t::LIJN))
            .border_color(rgb(th.line_strong))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(t::H_TITELBALK))
                    .px(px(t::PAD))
                    .bg(rgb(th.bar))
                    .border_b(px(t::LIJN))
                    .border_color(rgb(th.line))
                    .font_weight(FontWeight::BOLD)
                    .child(self.kop),
            )
            .children(self.inhoud)
            .child(div().flex().justify_end().gap(px(8.0)).p(px(t::PAD)).border_t(px(t::LIJN)).border_color(rgb(th.line)).children(self.knoppen));
        let achter = div()
            .id("dialoog-achter")
            .flex()
            .items_center()
            .justify_center()
            .w(maat.width)
            .h(maat.height)
            .occlude()
            .on_mouse_down(MouseButton::Left, self.sluit)
            .child(vak);
        // Over het hele venster, waar de dialoog ook getekend wordt.
        deferred(anchored().position(point(px(0.0), px(0.0))).child(achter)).with_priority(3)
    }
}
