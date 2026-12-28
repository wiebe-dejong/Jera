use std::path::{Path, PathBuf};

use gpui_kit::{
    base::text::{TextView, TextViewState, TextViewStyle},
    *,
};

use crate::thema::{self, Thema};

pub(super) const BREED: f32 = 760.0;

pub(super) fn toon(tekst: &Entity<TextViewState>, pad: &Path, th: &Thema, window: &Window) -> AnyElement {
    let map = pad.parent().map(Path::to_path_buf).unwrap_or_default();
    let beeld_map = map.clone();
    let mute = th.mute;
    let marge = ((window.viewport_size().width - px(BREED)) / 2.0).max(px(32.0));
    TextView::new(tekst)
        .style(stijl(th))
        .selectable(true)
        .scrollable(true)
        .image_source(move |uri| bron(uri, &beeld_map, mute))
        .on_link_click(move |url, _, _, cx| link(url, &map, cx))
        .size_full()
        .px(marge)
        .py(px(28.0))
        .whitespace_normal()
        .into_any_element()
}

fn stijl(th: &Thema) -> TextViewStyle {
    let kleur = |c: u32| -> Hsla { rgb(c).into() };
    let lijn = kleur(th.line);
    TextViewStyle::default()
        .with_foreground(kleur(th.ink))
        .with_muted_foreground(kleur(th.mute))
        .with_link(kleur(th.ink))
        .with_selection(kleur(th.line_strong))
        .with_code_background(kleur(th.bar))
        .with_inline_code(HighlightStyle { color: Some(kleur(th.ink)), background_color: Some(kleur(th.bar)), ..Default::default() })
        .with_border(lijn)
        .with_table_head(StyleRefinement::default().bg(kleur(th.bar)).font_weight(FontWeight::BOLD))
        .with_heading(|_| StyleRefinement::default().text_size(px(thema::TEKST)).font_weight(FontWeight::BOLD))
        .with_code_block(
            StyleRefinement::default()
                .font_family(thema::LETTER)
                .text_size(px(thema::TEKST))
                .bg(kleur(th.bg))
                .border_1()
                .border_color(lijn)
                .p(px(thema::PAD)),
        )
        .with_dark(!th.licht)
}

fn bron(uri: &SharedUri, map: &Path, mute: u32) -> ImageSource {
    let tekst = uri.as_ref();
    if tekst.starts_with("//") || tekst.contains("://") && !tekst.starts_with("file://") {
        let svg = include_str!("../../iconen/zwartwit/image.svg").replace("black", &format!("#{mute:06x}"));
        return ImageSource::Image(std::sync::Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes())));
    }
    ImageSource::Resource(Resource::Path(pad(tekst.trim_start_matches("file://"), map).into()))
}

fn naar_buiten(url: &str) -> bool {
    ["http://", "https://", "mailto:"].iter().any(|begin| url.get(..begin.len()).is_some_and(|b| b.eq_ignore_ascii_case(begin)))
}

fn link(url: &str, map: &Path, cx: &mut App) {
    if url.starts_with('#') {
        return;
    }
    if naar_buiten(url) {
        return cx.open_url(url);
    }
    if url.contains("://") && !url.starts_with("file://") {
        return;
    }
    let deel = url.trim_start_matches("file://").split('#').next().unwrap_or_default();
    let pad = pad(deel, map);
    cx.defer(move |cx| super::open_pad(&pad, cx));
}

fn pad(tekst: &str, map: &Path) -> PathBuf {
    let tekst = ontcijfer(tekst);
    match tekst.strip_prefix("~/") {
        Some(rest) => crate::thuis().join(rest),
        None => map.join(tekst),
    }
}

pub fn ontcijfer(tekst: &str) -> String {
    let bytes = tekst.as_bytes();
    let mut uit = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| tekst.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok()))
            .flatten();
        match hex {
            Some(b) => {
                uit.push(b);
                i += 3;
            }
            None => {
                uit.push(bytes[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&uit).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[::core::prelude::v1::test]
    fn alleen_web_en_mail_naar_buiten() {
        for url in ["https://example.com", "HTTP://example.com", "mailto:a@example.com"] {
            assert!(naar_buiten(url), "{url}");
        }
        for url in ["shortcuts://run-shortcut?name=x", "smb://server/map", "file:///a.command", "tel:112", "setup.command", "é"] {
            assert!(!naar_buiten(url), "{url}");
        }
    }
}
