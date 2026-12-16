// «Звук» в приложении «Музыка»: карточка справа от плеера (на широком окне — занимает пустое место, неко: «там просто куча
// пустого пространства») и страница «Звук» со всем сразу. Данные — audiofx.rs (MPD и PipeWire), строки страницы — общие строки
// настроек (settings::Rows).
// "Sound" in the "Music" app: a card to the right of the player (on a wide window it takes the empty room, neko: "there's just a
// heap of empty space") and the "Sound" page with everything. The data is audiofx.rs (MPD and PipeWire), the page rows are the
// shared settings rows (settings::Rows).

use amane::{Center, Column, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, Widget, children};

use crate::audiofx::{self, Fx};
use crate::l10n::t;
use crate::parts::{self, Sz};
use crate::settings::Rows;
use crate::sound::Sound;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const RG: [(&str, &str); 4] = [("off", "выкл"), ("track", "трек"), ("album", "альбом"), ("auto", "авто")];

fn balance_text(b: f32) -> String {
    let n = b.abs().round() as i32;
    if n == 0 { t("по центру").to_string() } else if b < 0.0 { format!("{} {n}", t("левее")) } else { format!("{} {n}", t("правее")) }
}

fn sleep_text() -> Option<String> {
    let f = Fx::read();
    if f.sleep_track {
        return Some(t("остановится в конце трека").to_string());
    }
    let left = f.sleep_at.map(|a| a.saturating_duration_since(std::time::Instant::now()))?;
    let m = left.as_secs() / 60;
    let s = left.as_secs() % 60;
    Some(format!("{} {m}:{s:02}", t("пауза через")))
}

// выбор таймера: "off", "15", "30", "60", "track" / the timer choice
fn sleep_cur() -> String {
    let f = Fx::read();
    if f.sleep_track { "track".into() } else if f.sleep_at.is_some() { "on".into() } else { "off".into() }
}

fn set_sleep(v: &str) {
    match v {
        "track" => audiofx::sleep_end_of_track(),
        "off" => audiofx::sleep_in(None),
        m => audiofx::sleep_in(m.parse().ok()),
    }
}

// подпись таблетки: значок, имя (режется, если длинное) и хвост, который не режется никогда (громкость, пресет), — по центру
// a pill's caption: an icon, a name (cut if long) and a tail that's never cut (the volume, the preset), centred
fn caption(_th: &Theme, w: f32, h: f32, glyph: &str, name: &str, tail: &str, ink: amane::Color) -> Rectangle {
    let fs = 13.5;
    let tail_w = if tail.is_empty() { 0.0 } else { crate::ui::text_width(tail, fs) + 4.0 };
    let icon_w = h * 0.34 + 8.0;
    let room = (w - 24.0 - icon_w - tail_w).max(20.0);
    let name_w = (crate::ui::text_width(name, fs) + 4.0).min(room);
    let mut row: Vec<Box<dyn Widget>> = vec![
        Box::new(icon(glyph, h * 0.34, ink)),
        Box::new(gap(8.0, 1.0)),
        Box::new(Rectangle::new().width(name_w).height(h).align_child(amane::Align::Start, amane::Align::Center).child(label(name.to_string(), fs, ink).elide())),
    ];
    if !tail.is_empty() {
        row.push(Box::new(Rectangle::new().width(tail_w).height(h).align_child(amane::Align::Start, amane::Align::Center).child(label(tail.to_string(), fs, ink))));
    }
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(Row::new(row).height(h).align(Center))
}

// таблетка / a pill
#[allow(clippy::too_many_arguments)]
fn pill(th: &Theme, hov: &Hover, id: &'static str, w: f32, h: f32, cap: &Cap, f: impl Fn(amane::Button) + 'static) -> Box<dyn Widget> {
    let (fill, ink) = pill_tone(th, hov.is(id), cap.lit);
    Box::new(crate::motion::pressable(Rectangle::new().width(w).height(h).radius(h / 2.0).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(f)
        .child(caption(th, w, h, cap.glyph, &cap.name, &cap.tail, ink)), id))
}

fn pill_tone(th: &Theme, hot: bool, lit: bool) -> (amane::Color, amane::Color) {
    if lit { (if hot { crate::theme::tone_of(th.accent, 0.85, 0.5) } else { th.accent.c() }, th.on_accent.c()) }
    else { (if hot { th.tonal_hi() } else { th.frame_hi.c() }, th.text.c()) }
}

// полоса инструментов под плеером: громкость, эквалайзер, таймер сна — тихими таблетками. Щелчок разворачивает таблетку в
// панель поверх текста (рисунок неко): панель начинается копией таблетки (тот же размер, цвет, подпись), а сама таблетка под
// ней прячется; дальше панель мягко растёт вниз и чуть вширь, подпись тускнеет, но не меняет размер. Сворачивается щелчком по
// подписи, другой таблеткой (обе анимируются) или сама — через 2.5 с без курсора над ней
// the tools strip under the player: the volume, the equaliser, the sleep timer as quiet pills. A click unfolds a pill into a panel
// over the lyrics (neko's drawing): the panel starts as a copy of the pill (the same size, colour, caption) while the pill hides
// under it; then the panel softly grows down and a little wider, the caption dims but keeps its size. It folds on a click on the
// caption, on another pill (both animate) or by itself after 2.5 s with no pointer over it

thread_local! {
    static OPEN: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    // курсор над панелью и когда ушёл / the pointer over the panel and when it left
    static OVER: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static LEFT_AT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) };
}

const KS: [&str; 3] = ["mfx-k0", "mfx-k1", "mfx-k2"];

fn toggle(i: usize) {
    OPEN.with(|o| o.set(if o.get() == Some(i) { None } else { Some(i) }));
    OVER.with(|o| o.set(true));
    LEFT_AT.with(|l| l.set(None));
    crate::theme::touch();
}

pub fn fold() {
    OPEN.with(|o| o.set(None));
    crate::theme::touch();
}

struct Now {
    format: String,
    sinks: Vec<(String, String, u8)>,
    def: String,
    vol: u8,
}

fn now(file: &str) -> Now {
    audiofx::want();
    let format = { let f = Fx::read(); audiofx::format_line(file, &f.format) };
    let s = Sound::read();
    let vol = s.sinks.iter().find(|d| d.name == s.default_sink).map(|d| d.volume).unwrap_or(0);
    Now { format, sinks: s.sinks.iter().map(|d| (d.name.clone(), d.label.clone(), d.volume)).collect(), def: s.default_sink.clone(), vol }
}

struct Cap {
    glyph: &'static str,
    name: String,
    tail: String,
    lit: bool,
}

fn caps(n: &Now) -> [Cap; 3] {
    let out = n.sinks.iter().find(|(k, _, _)| *k == n.def).map(|(_, l, _)| l.to_lowercase()).unwrap_or_else(|| "—".into());
    let eq_on = crate::eq::on();
    let cur = crate::eq::preset();
    let preset = crate::eq::PRESETS.iter().find(|(k, _, _)| *k == cur).map(|(_, l, _)| t(l)).unwrap_or(t("свой"));
    let sleep = sleep_text();
    [
        Cap { glyph: if n.vol == 0 { "vol_off" } else { "vol_up" }, name: out, tail: format!(" • {}%", n.vol), lit: false },
        Cap { glyph: "sliders", name: t("эквалайзер").to_string(), tail: if eq_on { format!(" • {preset}") } else { String::new() }, lit: eq_on },
        Cap { glyph: "moon", name: sleep.clone().unwrap_or_else(|| t("таймер сна").to_string()), tail: String::new(), lit: sleep.is_some() },
    ]
}

pub fn pill_w(w: f32) -> f32 {
    ((w - 16.0) / 3.0).floor().min(240.0)
}

pub fn pill_h(sz: Sz) -> f32 {
    (sz.ctl() * 0.9).round()
}

pub fn strip(th: &Theme, hov: &Hover, sz: Sz, w: f32, file: &str) -> (Rectangle, f32) {
    let n = now(file);
    let ph = pill_h(sz);
    let pw = pill_w(w);
    let cs = caps(&n);
    let mut row: Vec<Box<dyn Widget>> = Vec::new();
    for (i, cap) in cs.iter().enumerate() {
        let id = ["mfx-p0", "mfx-p1", "mfx-p2"][i];
        // пока панель этой таблетки видна (и пока сворачивается) — таблетки под ней нет / while this pill's panel shows (and while it
        // folds) the pill under it is hidden
        let shown = crate::motion::morph_soft(KS[i], OPEN.with(std::cell::Cell::get) == Some(i)) > 0.01;
        row.push(if shown { Box::new(Rectangle::new().width(pw).height(ph)) } else { pill(th, hov, id, pw, ph, cap, move |_| toggle(i)) });
    }
    let fmt_h = 18.0;
    let row_w = pw * 3.0 + 16.0;
    let h = ph + 8.0 + fmt_h;
    let col = Column::new(children![
        Rectangle::new().width(w).height(ph).align_child(Center, Center).child(Row::new(row).gap(8.0).width(row_w)),
        gap(1.0, 8.0),
        Rectangle::new().width(w).height(fmt_h).align_child(Center, Center).child(label(n.format.clone(), 12.0, th.text_dim.a(0.8))),
    ]);
    (Rectangle::new().width(w).height(h).child(col), h)
}

// заряд у bluetooth-выхода (bluez_output.AA_BB_…): только он, а не громкость — громкость уже в ползунке (неко: «у моих динамиков
// заряд 55%, лол») / the charge of a bluetooth output (bluez_output.AA_BB_…): only that, not the volume, which is already in the
// slider (neko: "my speakers have a 55% charge, lol")
fn battery_of(sink: &str) -> Option<u8> {
    let mac = sink.strip_prefix("bluez_output.")?.split('.').next()?.replace('_', ":");
    crate::bt::Bt::read().devices.iter().find(|d| d.mac.eq_ignore_ascii_case(&mac)).and_then(|d| d.battery)
}

// плитка выбора внутри панели / a choice tile inside the panel
#[allow(clippy::too_many_arguments)]
fn choice(th: &Theme, hov: &Hover, id: &'static str, w: f32, on: bool, text: &str, right: &str, f: impl Fn() + 'static) -> (Box<dyn Widget>, f32) {
    let h = if on { 60.0 } else { 44.0 };
    let soft = parts::mix_color(th.frame_hi.c(), th.text.c(), 0.07);
    let (fill, ink) = if on { (th.quiet(), th.on_quiet()) }
        else if hov.is(id) { (parts::mix_color(th.frame_hi.c(), th.text.c(), 0.12), th.text.c()) }
        else { (soft, th.text.c()) };
    let pad = 16.0;
    let rw = if right.is_empty() { 0.0 } else { crate::ui::text_width(right, 18.0) + 30.0 };
    let name = label(text.to_string(), 14.5, ink).weight(if on { amane::Weight::Bold } else { crate::theme::base_weight() }).elide();
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(w - 2.0 * pad - rw).height(if on { 32.0 } else { h })
        .translate(pad, if on { 6.0 } else { 0.0 }).align_child(amane::Align::Start, amane::Align::Center).child(name))];
    if !right.is_empty() {
        layers.push(Box::new(Rectangle::new().width(rw).height(28.0).translate(w - pad - rw, h - 34.0).align_child(amane::Align::End, amane::Align::Center)
            .child(Row::new(children![icon("battery_full", 14.0, ink), gap(4.0, 1.0), label(right.to_string(), 18.0, ink).weight(amane::Weight::Bold)]).align(Center))));
    }
    (Box::new(crate::motion::pressable(Rectangle::new().width(w).height(h).radius(12.0).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(amane::Stack::new(layers)), id)), h)
}

// панели: развёрнутая и те, что ещё сворачиваются / the panels: the unfolded one and those still folding
pub fn panels(th: &Theme, hov: &Hover, sz: Sz, w: f32, file: &str, open_page: fn()) -> Vec<(usize, Rectangle, f32)> {
    let open = OPEN.with(std::cell::Cell::get);
    // сама сворачивается через 2.5 с без курсора / it folds by itself after 2.5 s with no pointer
    if open.is_some() && !OVER.with(std::cell::Cell::get) {
        match LEFT_AT.with(std::cell::Cell::get) {
            Some(at) if at.elapsed().as_secs_f32() > 2.5 => fold(),
            Some(_) => crate::carrier::tick(),
            None => LEFT_AT.with(|l| l.set(Some(std::time::Instant::now()))),
        }
    }
    let open = OPEN.with(std::cell::Cell::get);
    let n = now(file);
    let cs = caps(&n);
    let mut out = Vec::new();
    for i in 0..3 {
        let k = crate::motion::morph_soft(KS[i], open == Some(i)).max(0.0);
        if k < 0.01 {
            continue;
        }
        out.push((i, one(th, hov, sz, w, &n, &cs[i], i, k, open_page), 0.0));
    }
    out.into_iter().map(|(i, (r, pw), _)| (i, r, pw)).collect()
}

#[allow(clippy::too_many_arguments)]
fn one(th: &Theme, hov: &Hover, sz: Sz, w: f32, n: &Now, cap: &Cap, i: usize, k: f32, open_page: fn()) -> (Rectangle, f32) {
    let kk = k.min(1.0);
    let ph = pill_h(sz);
    let pw = pill_w(w);
    // чуть шире таблетки — ровно настолько, чтобы влезли плитки (неко: «немного расширить — ок, но ты перебарщиваешь»)
    // a little wider than the pill, just enough for the tiles (neko: "widening a bit is ok, but you overdo it")
    let pw_open = (pw + 40.0).max(260.0);
    let pan_w = pw + (pw_open - pw) * kk;
    let pad = 14.0;
    let inner = pw_open - 2.0 * pad;
    let mut items: Vec<Box<dyn Widget>> = Vec::new();
    let mut body_h = 0.0;
    let mut add = |items: &mut Vec<Box<dyn Widget>>, (wd, h): (Box<dyn Widget>, f32)| {
        items.push(wd);
        items.push(Box::new(gap(1.0, 6.0)));
        body_h += h + 6.0;
    };
    match i {
        0 => {
            let d = n.def.clone();
            let (sl, _) = parts::value_slider_w(th, sz, inner, f64::from(n.vol), 0.0, 100.0, 1.0, format!("{}%", n.vol), move |x| crate::sound::set_sink_volume(&d, x as u8));
            add(&mut items, (Box::new(sl), sz.ctl()));
            add(&mut items, (Box::new(gap(1.0, 2.0)), 2.0));
            for (name, lbl, _) in &n.sinks {
                let on = *name == n.def;
                let n2 = name.clone();
                let id = crate::ui::id(format!("mfx-dev-{name}"));
                let bat = battery_of(name).map(|b| format!("{b}%")).unwrap_or_default();
                add(&mut items, choice(th, hov, id, inner, on, &lbl.to_lowercase(), &bat, move || crate::sound::use_sink(&n2)));
            }
        }
        1 => {
            let eq_on = crate::eq::on();
            let sw_row = Rectangle::new().width(inner).height(38.0).padding(Padding { top: 0.0, right: 2.0, bottom: 0.0, left: 4.0 }).child(Row::new(children![
                label(if eq_on { t("включён") } else { t("выключен") }, 14.0, th.text.c()),
                gap(Parent, 1.0),
                parts::family_switch(th, "mfx-eq-sw", eq_on, 0.85).cursor(Pointer).on_click(move |_| crate::eq::set_on(!eq_on)),
            ]).width(Parent).height(38.0).align(Center));
            add(&mut items, (Box::new(sw_row), 38.0));
            let cur = crate::eq::preset();
            for (key, l, _) in crate::eq::PRESETS.iter() {
                let k2 = key.to_string();
                let id = crate::ui::id(format!("mfx-pre-{key}"));
                add(&mut items, choice(th, hov, id, inner, *key == cur, t(l), "", move || { crate::eq::set_preset(&k2); if !crate::eq::on() { crate::eq::set_on(true) } }));
            }
            add(&mut items, choice(th, hov, "mfx-pre-more", inner, false, t("полосы и всё о звуке…"), "", move || { fold(); open_page() }));
        }
        _ => {
            let now = sleep_cur();
            let opts: [(&str, &str); 5] = [("off", t("не останавливать")), ("15", t("через 15 минут")), ("30", t("через 30 минут")), ("60", t("через час")), ("track", t("в конце трека"))];
            for (v, l) in opts {
                let v2 = v.to_string();
                let id = crate::ui::id(format!("mfx-sl-{v}"));
                let on = match v { "off" => now == "off", "track" => now == "track", _ => false };
                add(&mut items, choice(th, hov, id, inner, on, l, "", move || { set_sleep(&v2); fold() }));
            }
        }
    }
    let full_h = ph + 4.0 + body_h + pad;
    let h = ph + (full_h - ph) * k;
    // в начале панель — точная копия таблетки: тот же цвет, подпись того же размера; дальше подпись только тускнеет
    // at the start the panel is an exact copy of the pill: the same colour, a caption of the same size; then the caption only dims
    let (fill0, ink0) = pill_tone(th, false, cap.lit);
    let fill = parts::mix_color(fill0, th.frame_hi.c(), kk);
    let ink = parts::mix_color(ink0, th.text_dim.c(), kk);
    let head = Rectangle::new().width(pan_w).height(ph).cursor(Pointer).on_click(|_| fold())
        .child(caption(th, pan_w, ph, cap.glyph, &cap.name, &cap.tail, ink));
    let body = Rectangle::new().width(pan_w).height((h - ph).max(0.0)).padding(Padding { top: 4.0, right: pad, bottom: 0.0, left: pad })
        .opacity(((k - 0.3) / 0.7).clamp(0.0, 1.0))
        .child(Column::new(items).width(Parent));
    let r0 = ph / 2.0;
    let pan = Rectangle::new().width(pan_w).height(h).radius(r0 + (18.0 - r0) * kk).clip().fill(fill)
        .shadow(amane::Shadow::drop(amane::Color::rgba(0, 0, 0, (90.0 * kk) as u8)))
        .on_hover(|inside| {
            OVER.with(|o| o.set(inside));
            LEFT_AT.with(|l| l.set(if inside { None } else { Some(std::time::Instant::now()) }));
        })
        .child(Column::new(children![head, body]));
    (pan, pan_w)
}

fn kv(r: &mut Rows, th: &Theme, title: &str, value: &str) {
    let vw = crate::ui::text_width(value, 14.0) + 6.0;
    let (row, h) = r.row(title, "", Box::new(label(value.to_string(), 14.0, th.text.c())), vw);
    r.push((row, h));
}

// страница «Звук» / the "Sound" page
pub fn page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, file: &str) -> Rectangle {
    audiofx::want();
    let (fmt, rg) = { let f = Fx::read(); (f.format.clone(), f.replay_gain.clone()) };
    let (sinks, def, vol) = {
        let s = Sound::read();
        let v = s.sinks.iter().find(|d| d.name == s.default_sink).map(|d| d.volume).unwrap_or(0);
        (s.sinks.iter().map(|d| (d.name.clone(), d.label.clone())).collect::<Vec<_>>(), s.default_sink.clone(), v)
    };
    let (heading, _) = parts::page_heading(th, sz, w - 12.0, t("Звук"), t("куда, как громко и как долго"), None);
    let mut list: Vec<Box<dyn Widget>> = vec![Box::new(heading), Box::new(gap(1.0, 14.0))];
    let mut r = Rows::page(th, hov, sz, w - 12.0);
    r.head(t("вывод"), "vol_up");
    r.dropdown(t("Устройство"), t("куда идёт звук всей системы"), "mfx-sink", &def, &sinks, |v| crate::sound::use_sink(&v));
    let d2 = def.clone();
    r.stepper_fn(t("Громкость"), t("общая для системы"), "mfx-vol", f64::from(vol), 0.0, 100.0, 1.0, format!("{vol}%"),
        move |x| crate::sound::set_sink_volume(&d2, x as u8));
    let b = audiofx::balance();
    r.stepper_fn(t("Баланс"), t("лево ↔ право; держится, как ни крути громкость"), "mfx-bal", f64::from(b) + 100.0, 0.0, 200.0, 5.0,
        balance_text(b), |x| audiofx::set_balance(x as f32 - 100.0));
    r.head("MPD", "music");
    let rg_opts: Vec<(String, String)> = RG.iter().map(|(v, l)| (v.to_string(), t(l).to_string())).collect();
    r.chips_fn(t("Выравнивание громкости"), t("ReplayGain: треки (или альбомы целиком) звучат одинаково громко; «авто» — по альбому, если играет альбом подряд"),
        "mfx-rg", &rg, &rg_opts, |v| audiofx::set_replay_gain(&v));
    r.count(t("Плавный переход"), t("секунды: конец трека перетекает в следующий"), "crossfade", 3.0, 0.0, 15.0, 1.0, t("нет"), t(" с"));
    // эквалайзер — для всей системы, на PipeWire (eq.rs) / the equaliser: system-wide, on PipeWire (eq.rs)
    r.head(t("эквалайзер"), "sliders");
    let on = crate::eq::on();
    r.switch_fn(t("Эквалайзер"), t("для всей системы, через PipeWire; полосы тянутся мышкой и звучат сразу"), on, move || crate::eq::set_on(!on));
    let mut presets: Vec<(String, String)> = crate::eq::PRESETS.iter().map(|(k, l, _)| (k.to_string(), t(l).to_string())).collect();
    let cur = crate::eq::preset();
    if cur == "custom" {
        presets.push(("custom".into(), t("свой").into()));
    }
    r.dropdown(t("Пресет"), t("отправная точка — дальше подкрути полосы"), "mfx-eq-p", &cur, &presets, |v| crate::eq::set_preset(&v));
    let bw = w - 12.0;
    let bh = 230.0;
    r.push((Rectangle::new().width(bw).height(bh).padding(Padding { top: 16.0, right: 24.0, bottom: 12.0, left: 24.0 })
        .child(crate::eq::bands(th, bw - 48.0, bh - 28.0, true)), bh));
    r.head(t("таймер сна"), "moon");
    let sl_opts: Vec<(String, String)> = [("off", t("нет")), ("15", t("15 мин")), ("30", t("30 мин")), ("60", t("1 ч")), ("track", t("в конце трека"))]
        .iter().map(|(v, l)| (v.to_string(), l.to_string())).collect();
    r.chips_fn(t("Остановить"), &sleep_text().unwrap_or_else(|| t("музыка встанет на паузу сама").to_string()), "mfx-sleep", &sleep_cur(), &sl_opts, |v| set_sleep(&v));
    r.head(t("поток"), "info");
    kv(&mut r, th, t("Формат"), &audiofx::format_line(file, &fmt).split(" · ").next().map(String::from).filter(|x| !x.is_empty()).unwrap_or_else(|| "—".into()));
    kv(&mut r, th, t("Частота"), &if fmt.rate > 0 { format!("{} {}", fmt.rate, t("Гц")) } else { "—".into() });
    kv(&mut r, th, t("Разрядность"), &match fmt.bits.as_str() { "" => "—".to_string(), "f" => format!("32 {} float", t("бит")), b => format!("{b} {}", t("бит")) });
    kv(&mut r, th, t("Каналы"), &match fmt.channels { 0 => "—".to_string(), 1 => t("моно").to_string(), 2 => t("стерео").to_string(), n => n.to_string() });
    kv(&mut r, th, t("Битрейт"), &if fmt.kbps > 0 { format!("{} {}", fmt.kbps, t("кбит/с")) } else { "—".into() });
    list.extend(r.finish());
    list.push(Box::new(gap(1.0, 24.0)));
    Rectangle::new().width(w).height(h).child(ScrollArea::new("mfx-page", Column::new(list).width(Parent)).width(Parent).height(h))
}
