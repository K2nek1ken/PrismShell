// витрина кастомизации (по мотивам хабов кастомизации Android-прошивок, неко: «витрина-хаб с превью»): всё, что меняет облик
// целиком, — крупными карточками с превью, щелчок применяет сразу. Превью — не картинки, а маленький макет стола в настоящих
// цветах: наборы вида, схемы цветов из обоев (посчитаны по нынешним обоям), тема, частицы, форма значков. Тонкая настройка —
// в разделе «Вид», витрина — чтобы выбрать глазами
// the customisation showcase (after the customisation hubs of Android ROMs, neko: "a showcase hub with previews"): everything that
// changes the look as a whole, as big cards with previews, a click applies at once. The previews aren't pictures but a tiny desktop
// mockup in the real colours: look presets, colour schemes from the wallpaper (computed for the current wallpaper), the theme,
// particles, the icon shape. Fine tuning lives in "Look"; the showcase is for choosing by eye

use amane::{Center, Color, Column, Padding, Pointer, Rectangle, Row, Stack, Widget};
use serde_json::json;

use crate::deco::Form;
use crate::l10n::t;
use crate::state::Hover;
use crate::theme::{Preview, Theme, set_setting};
use crate::ui::{gap, icon, label};

const GAP: f32 = 10.0;
const PAD: f32 = 14.0;

fn mode(th: &Theme) -> String {
    let m = th.s("themeMode");
    if m == "light" || m == "amoled" { m } else { String::from("dark") }
}

// карточка: превью, подпись под ним; выбранная — в рамке акцента / a card: the preview, its caption below; the chosen one in an
// accent ring
#[allow(clippy::too_many_arguments)]
fn card(th: &Theme, hov: &Hover, key: &str, w: f32, ph: f32, on: bool, preview: Box<dyn Widget>, name: &str,
        click: impl Fn() + 'static) -> Rectangle {
    let id = crate::ui::id(format!("show-{key}"));
    let hover = hov.is(id);
    let ring = if on { th.accent.c() } else if hover { th.line.c() } else { Color::TRANSPARENT };
    Rectangle::new().width(w).height(ph + 30.0).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| click())
        .child(Column::new(vec![
            Box::new(Rectangle::new().width(w).height(ph).radius(14.0).border(2.0, ring).padding(3.0)
                .child(Rectangle::new().width(w - 6.0).height(ph - 6.0).radius(11.0).child(Row::new(vec![preview])))) as Box<dyn Widget>,
            Box::new(Rectangle::new().width(w).height(26.0).align_child(Center, Center)
                .child(label(name.to_string(), 12.5, if on { th.accent.c() } else { th.text.c() }).elide())),
        ]))
}

// сколько карточек влезает в строку и какой они ширины, чтобы строка заполнялась целиком
// how many cards fit a row and how wide they are, so the row fills up
fn fit(w: f32, min_w: f32) -> f32 {
    let inner = w - 2.0 * PAD;
    let per = (((inner + GAP) / (min_w + GAP)).floor()).max(1.0);
    ((inner - GAP * (per - 1.0)) / per).floor()
}

// сетка карточек в одной плитке настроек / a grid of cards in one settings tile
fn grid(cards: Vec<Rectangle>, card_w: f32, card_h: f32, w: f32) -> (Rectangle, f32) {
    let inner = w - 2.0 * PAD;
    let per = (((inner + GAP) / (card_w + GAP)).floor() as usize).max(1);
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    let mut it = cards.into_iter().peekable();
    while it.peek().is_some() {
        let line: Vec<Box<dyn Widget>> = it.by_ref().take(per).map(|c| Box::new(c) as Box<dyn Widget>).collect();
        rows.push(Box::new(Row::new(line).gap(GAP)));
    }
    let n = rows.len() as f32;
    let h = n * card_h + (n - 1.0).max(0.0) * GAP + 2.0 * PAD;
    (Rectangle::new().width(w).height(h).padding(PAD).child(Column::new(rows).gap(GAP)), h)
}

// макет стола: окно, карточка с фигурой, панель снизу, частицы на свободном месте / the desktop mockup: a window, a card with a
// shape, the bar at the bottom, particles on the free space
#[allow(clippy::too_many_arguments)]
fn mock(p: &Preview, w: f32, h: f32, win_r: f32, shape: Option<Form>, parts: Option<&str>, diamond_dots: bool) -> Box<dyn Widget> {
    let r = (win_r * 0.35).clamp(1.5, 9.0);
    let (ww, wh) = (w * 0.56, h * 0.58);
    let mut kids: Vec<Box<dyn Widget>> = vec![
        Box::new(Rectangle::new().width(w).height(h).fill(p.frame)),
        // окно: строка заголовка и две строки текста / a window: a title line and two lines of text
        Box::new(Rectangle::new().width(ww).height(wh).radius(r).fill(p.surface).translate(w * 0.07, h * 0.08)
            .padding(Padding { top: wh * 0.16, right: 0.0, bottom: 0.0, left: ww * 0.1 })
            .child(Column::new(vec![
                Box::new(Rectangle::new().width(ww * 0.36).height(4.0).radius(2.0).fill(p.accent2)) as Box<dyn Widget>,
                Box::new(gap(1.0, wh * 0.14)),
                Box::new(Rectangle::new().width(ww * 0.72).height(3.0).radius(1.5).fill(p.text_dim)),
                Box::new(gap(1.0, wh * 0.08)),
                Box::new(Rectangle::new().width(ww * 0.5).height(3.0).radius(1.5).fill(p.text_dim)),
            ]))),
    ];
    // карточка с фигурой (стиль фигур набора) / a card with a shape (the preset's shape style)
    let (cw, ch) = (w * 0.24, h * 0.36);
    let d = cw.min(ch) * 0.62;
    let deco: Box<dyn Widget> = match shape {
        Some(f) => Box::new(crate::deco::form_with(d, f, 0.0, p.accent, gap(1.0, 1.0))),
        None => Box::new(Rectangle::new().width(d).height(d).radius(d / 2.0).fill(p.accent)),
    };
    kids.push(Box::new(Rectangle::new().width(cw).height(ch).radius(r).fill(p.surface_hi).translate(w * 0.69, h * 0.08)
        .align_child(Center, Center).child(Row::new(vec![deco]))));
    // панель: акцентная «таблетка» и точки страниц / the bar: an accent pill and the page dots
    let bh = h * 0.13;
    let dot = bh * 0.32;
    let dots: Vec<Box<dyn Widget>> = (0..4).map(|i| -> Box<dyn Widget> {
        Box::new(Rectangle::new().width(dot).height(dot).radius(if diamond_dots { 1.0 } else { dot / 2.0 })
            .fill(if i == 0 { p.accent } else { p.text_dim }))
    }).collect();
    kids.push(Box::new(Rectangle::new().width(w * 0.86).height(bh).radius(r.max(bh * 0.3)).fill(p.surface).translate(w * 0.07, h * 0.8)
        .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: bh * 0.35 }).align_child(amane::Start, Center)
        .child(Row::new(vec![
            Box::new(Rectangle::new().width(bh * 1.4).height(bh * 0.5).radius(bh * 0.25).fill(p.accent)) as Box<dyn Widget>,
            Box::new(gap(bh * 0.4, 1.0)),
            Box::new(Row::new(dots).gap(dot * 0.7).align(Center)),
        ]).align(Center))));
    // частицы — там, где стол свободен / particles where the desktop is free
    if let Some(kind) = parts {
        let spots = [(0.70, 0.52, 0.0, 3), (0.84, 0.60, 1.0, 9), (0.77, 0.69, 0.5, 15), (0.12, 0.70, 0.8, 20), (0.40, 0.71, 0.3, 6)];
        for (x, y, c, step) in spots {
            let col = if c < 0.4 { p.accent } else if c < 0.75 { p.accent2 } else { p.text };
            if let Some(s) = crate::particles::sample(kind, h * 0.075, col, step) {
                kids.push(Box::new(Rectangle::new().width(h * 0.075).height(h * 0.075).translate(w * x, h * y).child(Row::new(vec![s]))));
            }
        }
    }
    Box::new(Rectangle::new().width(w).height(h).radius(10.0).child(Stack::new(kids).width(w).height(h)))
}

fn current_shape(_th: &Theme) -> (Option<Form>, bool) {
    (Some(Form::Flower), false)
}

// ─── группы / groups ───

fn schemes(th: &Theme, hov: &Hover, w: f32) -> (Rectangle, f32) {
    let cw = fit(w, 140.0);
    let ph = (cw * 0.62).round();
    let m = mode(th);
    let adaptive = crate::palette::accent_mode() == "adaptive";
    let cur = { let x = th.s("scheme"); if x.is_empty() { String::from("tonal") } else { x } };
    let (shape, dots) = current_shape(th);
    let win_r = th.n("windowRadius", 20.0) as f32;
    let list = [("tonal", t("тональная")), ("neutral", t("нейтральная")), ("vibrant", t("яркая")), ("expressive", t("выразительная")),
        ("fidelity", t("точная")), ("content", t("по обоям")), ("rainbow", t("радуга")), ("fruit", t("фруктовая"))];
    let mut cards: Vec<Rectangle> = Vec::new();
    let mut no_colors = false;
    for (key, name) in list {
        let preview: Box<dyn Widget> = match crate::palette::scheme_preview(key) {
            Some(Some(pal)) => mock(&crate::theme::preview_colors(&pal, &m), cw - 6.0, ph - 6.0, win_r, shape, None, dots),
            // у обоев нет цветов (или обоев нет) — схемы не из чего строить / the wallpaper has no colours (or there's none)
            Some(None) => {
                no_colors = true;
                break;
            }
            // обои ещё разбираются / the wallpaper is still being analysed
            None => Box::new(Rectangle::new().width(cw - 6.0).height(ph - 6.0).fill(th.surface_hi.c()).align_child(Center, Center)
                .child(label(t("считаю цвета…").to_string(), 11.5, th.text_dim.c()))),
        };
        let k = key.to_string();
        cards.push(card(th, hov, &format!("scheme-{key}"), cw, ph, adaptive && cur == key, preview, name, move || {
            set_setting("scheme", json!(k));
            if crate::palette::accent_mode() != "adaptive" {
                crate::palette::set_accent("adaptive");
            }
        }));
    }
    let mono = crate::theme::preview_colors(&json!({ "frame": "#141414", "surface": "#1f1f1f", "surfaceHi": "#2a2a2a", "accent": "#e8e8e8",
        "accent2": "#b8b8b8", "text": "#f2f2f2", "textDim": "#9c9c9c" }), &m);
    if no_colors {
        cards.clear();
    }
    let accent_mode = crate::palette::accent_mode();
    cards.push(card(th, hov, "scheme-mono", cw, ph, accent_mode == "mono", mock(&mono, cw - 6.0, ph - 6.0, win_r, shape, None, dots),
        t("монохром"), || crate::palette::set_accent("mono")));
    let (g, h) = grid(cards, cw, ph + 30.0, w);
    if !no_colors {
        return (g, h);
    }
    // схемы строятся из цветов обоев: подсказать, откуда они возьмутся / the schemes come from the wallpaper's colours: say where
    let note = label(t("схемы появятся, когда выбраны обои — цвета берутся из них").to_string(), 12.5, th.text_dim.c());
    (Rectangle::new().width(w).height(h + 30.0).child(Column::new(vec![
        Box::new(Rectangle::new().width(w).height(30.0).padding(Padding { top: 14.0, right: 0.0, bottom: 0.0, left: PAD }).child(note))
            as Box<dyn Widget>,
        Box::new(g),
    ])), h + 30.0)
}

// акцент из обоев: «авто» и главные цвета обоев, каждый — макетом стола в своих цветах (неко, 16.12: «выбор акцента на
// витрину»); только для цветов от обоев
// the accent from the wallpaper: "auto" and the wallpaper's main colours, each as a desktop mockup in its colours (neko, 16 Dec:
// "the accent choice onto the showcase"); only for colours from the wallpaper
fn accents(th: &Theme, hov: &Hover, w: f32) -> Option<(Rectangle, f32)> {
    if crate::palette::accent_mode() != "adaptive" {
        return None;
    }
    let seeds = crate::palette::seeds();
    if seeds.is_empty() {
        return None;
    }
    let cw = fit(w, 110.0);
    let ph = (cw * 0.62).round();
    let m = mode(th);
    let scheme = { let x = th.s("scheme"); if x.is_empty() { String::from("tonal") } else { x } };
    let cur = th.n("seedHue", -1.0) as i64;
    let (shape, dots) = current_shape(th);
    let win_r = th.n("windowRadius", 20.0) as f32;
    let preview = |hue: u32, dot: Color| -> Box<dyn Widget> {
        match crate::palette::seed_preview(hue, &scheme) {
            Some(pal) => mock(&crate::theme::preview_colors(&pal, &m), cw - 6.0, ph - 6.0, win_r, shape, None, dots),
            // ещё считается — просто цвет / still being worked out: just the colour
            None => Box::new(Rectangle::new().width(cw - 6.0).height(ph - 6.0).fill(th.surface_hi.c()).align_child(Center, Center)
                .child(Rectangle::new().width(28.0).height(28.0).radius(amane::Round).fill(dot))),
        }
    };
    let dot_of = |col: &str| crate::theme::Rgba::parse(col, false).map(|x| x.c()).unwrap_or(th.accent.c());
    // «авто» берёт самый заметный цвет обоев — его и показываем / "auto" takes the wallpaper's most prominent colour, so that's shown
    let mut cards = vec![card(th, hov, "seed-auto", cw, ph, cur < 0, preview(seeds[0].0, dot_of(&seeds[0].1)), t("авто"),
        || set_setting("seedHue", json!(-1)))];
    for (i, (hue, col)) in seeds.iter().enumerate() {
        let h = *hue;
        cards.push(card(th, hov, &format!("seed-{h}"), cw, ph, cur == h as i64, preview(h, dot_of(col)),
            &format!("{} {}", t("цвет"), i + 1), move || set_setting("seedHue", json!(h))));
    }
    Some(grid(cards, cw, ph + 30.0, w))
}

fn themes(th: &Theme, hov: &Hover, w: f32) -> (Rectangle, f32) {
    let cw = fit(w, 140.0);
    let ph = (cw * 0.62).round();
    let pal = crate::theme::palette_json();
    let cur = mode(th);
    let (shape, dots) = current_shape(th);
    let win_r = th.n("windowRadius", 20.0) as f32;
    let cards = [("dark", t("тёмная")), ("amoled", t("амолед")), ("light", t("светлая"))].iter().map(|(key, name)| {
        let k = key.to_string();
        card(th, hov, &format!("mode-{key}"), cw, ph, cur == *key,
             mock(&crate::theme::preview_colors(&pal, key), cw - 6.0, ph - 6.0, win_r, shape, None, dots), name,
             move || set_setting("themeMode", json!(k)))
    }).collect();
    grid(cards, cw, ph + 30.0, w)
}

fn icon_shapes(th: &Theme, hov: &Hover, w: f32, p: &Preview) -> (Rectangle, f32) {
    let cw = fit(w, 88.0);
    let ph = 76.0;
    let cur = { let x = th.s("iconShape"); if x.is_empty() { String::from("none") } else { x } };
    let plate = crate::iconshape::plate(th);
    let cards = crate::iconshape::CHOICES.iter().map(|(key, name)| {
        let d = 44.0;
        let glyph = icon("apps", d * 0.5, p.accent);
        let body: Box<dyn Widget> = match crate::iconshape::by_key(key) {
            Some(shape) => Box::new(crate::iconshape::on_plate(shape, d, plate, glyph)),
            None => Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(glyph)),
        };
        let preview: Box<dyn Widget> = Box::new(Rectangle::new().width(cw - 6.0).height(ph - 6.0).fill(p.frame)
            .align_child(Center, Center).child(Row::new(vec![body])));
        let k = key.to_string();
        card(th, hov, &format!("shape-{key}"), cw, ph, cur == *key, preview, t(name), move || set_setting("iconShape", json!(k)))
    }).collect();
    grid(cards, cw, ph + 30.0, w)
}

// все группы витрины: подпись, значок, карточка / every showcase group: caption, icon, card
pub fn groups(th: &Theme, hov: &Hover, w: f32) -> Vec<(&'static str, &'static str, (Rectangle, f32))> {
    let p = crate::theme::preview_colors(&crate::theme::palette_json(), &mode(th));
    let mut out = vec![(t("цвета из обоев"), "palette", schemes(th, hov, w))];
    if let Some(a) = accents(th, hov, w) {
        out.push((t("акцент из обоев"), "palette", a));
    }
    out.push((t("тема"), "sun", themes(th, hov, w)));
    out.push((t("форма значков"), "apps", icon_shapes(th, hov, w, &p)));
    out
}
