// Полноценные окна сети и Bluetooth (неко, 13.11: «за пример разноса функционала я бы взял аналог на KDE»). Как в сетевых
// настройках и Bluetooth у KDE: слева — список (подключения или устройства) в своей зоне, справа — страница выбранного с
// вкладками строк настроек, внизу — строка состояния с главным переключателем. «Квадратная» семья, как настройки и окно VPN;
// мини-менеджеры (qs.rs) остаются для быстрых действий.
// The full network and Bluetooth windows (neko, 13 Nov: "I'd take the KDE counterpart as the example of how to lay out the
// functionality"). As in KDE's network and Bluetooth settings: the list (connections or devices) on the left in its own zone,
// the chosen one's page on the right with tabs of settings rows, and a status bar at the bottom with the main switch. The
// "square" family, like the settings and the VPN window; the mini-managers (qs.rs) stay for quick actions.

use std::cell::{Cell, RefCell};

use amane::{Center, Column, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, TextInput, Widget, children};

use crate::bt::{self, Bt};
use crate::l10n::t;
use crate::net::{self, Net};
use crate::parts::{self, Sz};
use crate::settings::Rows;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

// особые «выбранные» в списке сети: новая сеть и провод / special "chosen" entries in the network list: a new network and a wire
const NEW: &str = "\u{0}new";
const WIRE: char = '\u{1}';

thread_local! {
    static NET_SEL: RefCell<Option<String>> = const { RefCell::new(None) };
    static NET_TAB: Cell<usize> = const { Cell::new(0) };
    static BT_SEL: RefCell<Option<String>> = const { RefCell::new(None) };
    static NEW_HIDDEN: Cell<bool> = const { Cell::new(false) };
}

fn net_select(key: String) {
    if !key.starts_with(WIRE) && key != NEW {
        net::open_info(&key);
    }
    NET_SEL.with(|s| *s.borrow_mut() = Some(key));
    NET_TAB.with(|c| c.set(0));
    crate::theme::touch();
}

fn bt_select(mac: String) {
    bt::open_info(&mac);
    BT_SEL.with(|s| *s.borrow_mut() = Some(mac));
    crate::theme::touch();
}

// ─── общее: каркас, плитка списка, вкладки, строка состояния / shared: the frame, a list tile, tabs, the status bar ───

struct Frame {
    sz: Sz,
    side_w: f32,
    pw: f32,
    body_h: f32,
    status_h: f32,
}

fn frame(w: f32, h: f32) -> Frame {
    let sz = Sz::of(h);
    let side_w = (w * 0.3).clamp(260.0, 380.0);
    let (cl, cr) = sz.margins();
    let pw = w - side_w - cl - cr;
    let status_h = (sz.ctl() * 1.8).round();
    let body_h = h - sz.top() - status_h - 2.0 * sz.pad();
    Frame { sz, side_w, pw, body_h, status_h }
}

fn assemble(th: &Theme, f: &Frame, w: f32, h: f32, sidebar: Rectangle, body: Rectangle, status: Rectangle) -> Rectangle {
    let (cl, cr) = f.sz.margins();
    let right = Rectangle::new().width(w - f.side_w).height(h).padding(Padding { top: f.sz.top(), right: cr, bottom: f.sz.pad(), left: cl })
        .child(Column::new(children![body, gap(1.0, f.sz.pad()), status]).width(Parent));
    let _ = th;
    Rectangle::new().width(w).height(h).child(Row::new(children![sidebar, right]))
}

// подпись группы в списке / a group caption in the list
fn caption(th: &Theme, text: &str) -> Box<dyn Widget> {
    Box::new(Rectangle::new().width(Parent).height(30.0).padding(Padding { top: 8.0, right: 0.0, bottom: 0.0, left: 6.0 })
        .align_child(amane::Start, Center).child(label(text.to_string(), 12.5, th.text_dim.c()).weight(amane::Weight::Bold)))
}

// плитка списка: значок (у подключённого — на крутящейся печеньке), имя, подпись, справа — мелкое; выбранная — акцентом
// a list tile: the icon (on a spinning cookie for the connected one), the name, a caption, something small on the right; the
// chosen one in the accent
#[allow(clippy::too_many_arguments)]
fn tile(th: &Theme, hov: &Hover, sz: Sz, w: f32, id: &'static str, glyph: &str, title: &str, sub: &str, right: &str, chosen: bool, live: bool,
        dim: bool, f: impl Fn() + 'static) -> Box<dyn Widget> {
    let h = (sz.item() * 1.18).round();
    let (fill, ink, soft) = if chosen { (th.accent.c(), th.on_accent.c(), th.on_accent.a(0.75)) }
        else if hov.is(id) { (th.card_hi.c(), th.text.c(), th.text_dim.c()) }
        else { (th.frame_hi.c(), th.text.c(), th.text_dim.c()) };
    let d = (h * 0.62).round();
    let pic: Box<dyn Widget> = if live {
        let (plate, mark) = if chosen { (th.on_accent.c(), th.accent.c()) } else { (th.accent.c(), th.on_accent.c()) };
        Box::new(Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
            Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
                crate::shapes::path(crate::forms::of(crate::forms::Role::ManagerItem), d / 2.0, d / 2.0, d / 2.0, crate::kit::spin(th)), plate)) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
            Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, d * 0.46, mark))),
        ])))
    } else {
        Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(glyph, d * 0.46, if chosen { ink } else { soft })))
    };
    // ширина подписей — явно: иначе растяжимые подпись и промежуток делят место пополам и имя режется раньше времени
    // the captions' width is explicit: otherwise a stretchy caption and gap split the room in half and the name gets cut early
    let rw = if right.is_empty() { 0.0 } else { crate::ui::text_width(right, 11.5) + 8.0 };
    let tw = (w - 8.0 - 14.0 - d - 10.0 - rw).max(40.0);
    let mut words: Vec<Box<dyn Widget>> = vec![Box::new(label(title.to_string(), 14.0, ink).weight(if live || chosen { amane::Weight::Bold } else { crate::theme::base_weight() }).elide())];
    if !sub.is_empty() {
        words.push(Box::new(label(sub.to_string(), 11.5, soft).elide()));
    }
    let mut row: Vec<Box<dyn Widget>> = vec![pic, Box::new(gap(10.0, 1.0)), Box::new(Rectangle::new().width(tw).height(h).align_child(amane::Start, Center).child(Column::new(words).gap(1.0))), Box::new(gap(Parent, 1.0))];
    if !right.is_empty() {
        row.push(Box::new(label(right.to_string(), 11.5, soft)));
    }
    Box::new(Rectangle::new().width(Parent).height(h).radius(h / 2.0).fill(fill).cursor(Pointer).opacity(if dim { 0.6 } else { 1.0 })
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 8.0 })
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .child(Row::new(row).width(Parent).height(h).align(Center)))
}

// вкладки страницы — чипами, как группы в окне VPN / the page's tabs as chips, like the groups in the VPN window
fn tabs(th: &Theme, hov: &Hover, sz: Sz, w: f32, names: &[&str], cur: usize, set: fn(usize)) -> Rectangle {
    let h = (sz.ctl() * 0.86).round();
    let mut row: Vec<Box<dyn Widget>> = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let id = crate::ui::id(format!("devw-tab-{n}"));
        let tw = crate::ui::text_width(n, 12.5) + 30.0;
        let on = i == cur;
        let (fill, ink) = if on { (th.accent.c(), th.on_accent.c()) } else if hov.is(id) { (th.tonal_hi(), th.text.c()) } else { (th.frame_hi.c(), th.text.c()) };
        row.push(Box::new(Rectangle::new().width(tw).height(h).radius(h / 2.0).fill(fill).cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| set(i))
            .align_child(Center, Center)
            .child(label(n.to_string(), 12.5, ink).weight(if on { amane::Weight::Bold } else { crate::theme::base_weight() }))));
    }
    Rectangle::new().width(w).height(h).child(Row::new(row).gap(6.0).align(Center))
}

// главная кнопка страницы (акцентом) и тихая рядом / the page's main button (in the accent) and a quiet one next to it
fn action(th: &Theme, hov: &Hover, sz: Sz, id: &'static str, glyph: &str, text: &str, main: bool, danger: bool, f: impl Fn() + 'static) -> (Box<dyn Widget>, f32) {
    let c = sz.ctl();
    let w = crate::ui::text_width(text, 13.0) + if glyph.is_empty() { 36.0 } else { 58.0 };
    let (fill, ink) = if main {
        (if hov.is(id) { crate::theme::tone_of(th.accent, 0.85, 0.5) } else { th.accent.c() }, th.on_accent.c())
    } else {
        (if hov.is(id) { th.tonal_hi() } else { th.frame_hi.c() }, if danger { th.danger.c() } else { th.text.c() })
    };
    let mut inner: Vec<Box<dyn Widget>> = Vec::new();
    if !glyph.is_empty() {
        inner.push(Box::new(icon(glyph, c * 0.32, ink)));
        inner.push(Box::new(gap(8.0, 1.0)));
    }
    inner.push(Box::new(label(text.to_string(), 13.0, ink).weight(if main { amane::Weight::Bold } else { crate::theme::base_weight() })));
    (Box::new(crate::motion::pressable(Rectangle::new().width(w).height(c).radius(c / 2.0).fill(fill).cursor(Pointer)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| f())
        .align_child(Center, Center).child(Row::new(inner).align(Center)), id)), w)
}

fn actions_box(sz: Sz, list: Vec<(Box<dyn Widget>, f32)>) -> Box<dyn Widget> {
    let w: f32 = list.iter().map(|(_, w)| w + 8.0).sum();
    let items: Vec<Box<dyn Widget>> = list.into_iter().map(|(b, _)| b).collect();
    Box::new(Rectangle::new().width(w).height(sz.ctl()).child(Row::new(items).gap(8.0).align(Center)))
}

// строка состояния: точка, что происходит, подробности; справа — свои значения и главный переключатель
// the status bar: a dot, what's happening, the details; on the right, its own values and the main switch
#[allow(clippy::too_many_arguments)]
fn status(th: &Theme, sz: Sz, w: f32, h: f32, on: bool, state: &str, sub: &str, right: Vec<Box<dyn Widget>>, switch_id: &'static str,
          switch_on: bool, toggle: fn()) -> Rectangle {
    let dot = Rectangle::new().width(10.0).height(10.0).radius(amane::Round).fill(if on { th.accent.c() } else { th.text_dim.a(0.6) });
    let sw = parts::family_switch(th, switch_id, switch_on, 1.0).cursor(Pointer).on_click(move |_| toggle());
    let mut r = right;
    r.push(Box::new(gap(16.0, 1.0)));
    r.push(Box::new(sw));
    Rectangle::new().width(w).height(h).radius(sz.tile_r()).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 16.0 })
        .child(Row::new(children![
            dot,
            gap(12.0, 1.0),
            Column::new(children![
                label(state.to_string(), 14.0, th.text.c()).weight(amane::Weight::Bold),
                label(sub.to_string(), 11.5, th.text_dim.c()).elide(),
            ]).gap(2.0),
            gap(Parent, 1.0),
            Row::new(r).align(Center),
        ]).width(Parent).height(h).align(Center))
}

fn stat(th: &Theme, ic: &str, text: String) -> Box<dyn Widget> {
    Box::new(Row::new(children![icon(ic, 12.0, th.text_dim.c()), gap(4.0, 1.0), label(text, 13.0, th.text.c()).weight(amane::Weight::Bold)]).align(Center))
}

// сведение: название слева, значение справа в той же строке (а не вторая строка-подпись) / a fact: the name on the left, the
// value on the right of the same row (not a second caption line)
fn kv(r: &mut Rows, th: &Theme, title: &str, value: &str) {
    let vw = crate::ui::text_width(value, 14.0) + 6.0;
    let (row, h) = r.row(title, "", Box::new(label(value.to_string(), 14.0, th.text.c())), vw);
    r.push((row, h));
}

fn page(id: &'static str, w: f32, h: f32, mut list: Vec<Box<dyn Widget>>) -> Rectangle {
    list.push(Box::new(gap(1.0, 24.0)));
    Rectangle::new().width(w).height(h).child(ScrollArea::new(id, Column::new(list).width(Parent)).width(Parent).height(h))
}

// ─── сеть / the network ───

pub fn net_view(th: &Theme, w: f32, h: f32) -> Rectangle {
    let f = frame(w, h);
    let sz = f.sz;
    let (rx, tx) = { let s = net::Speed::read(); (s.rx, s.tx) };
    let hov = Hover::read();
    let n = Net::read();
    let cur = net::current(&n).cloned();
    let sel = NET_SEL.with(|s| s.borrow().clone())
        .or_else(|| (!n.info_for.is_empty()).then(|| n.info_for.clone()))
        .or_else(|| cur.as_ref().map(|c| c.ssid.clone()))
        .or_else(|| n.nets.first().map(|w| w.ssid.clone()))
        .unwrap_or_default();

    // ── слева: провод, сохранённые, рядом; внизу — «новая сеть» / left: wired, saved, nearby; "new network" at the bottom ──
    let lw = f.side_w - 2.0 * sz.pad();
    let mut list: Vec<Box<dyn Widget>> = Vec::new();
    if !n.wired.is_empty() {
        list.push(caption(th, t("провод")));
        for wd in &n.wired {
            let key = format!("{WIRE}{}", wd.dev);
            let id = crate::ui::id(format!("devw-wire-{}", wd.dev));
            let up = wd.state == "connected";
            let glyph = match wd.kind.as_str() { "gsm" => "cell", "usb" => "usb", _ => "ethernet" };
            let sub = if up { t("подключено").to_string() } else { wd.state.clone() };
            let k2 = key.clone();
            list.push(tile(th, &hov, sz, lw, id, glyph, if wd.con.is_empty() { &wd.dev } else { &wd.con }, &sub, "", sel == key, up, false, move || net_select(k2.clone())));
            list.push(Box::new(gap(1.0, 4.0)));
        }
    }
    for (title, saved) in [(t("сохранённые"), true), (t("рядом"), false)] {
        let nets: Vec<&net::Wifi> = n.nets.iter().filter(|x| x.saved == saved).collect();
        if nets.is_empty() {
            continue;
        }
        list.push(caption(th, title));
        for wf in nets {
            let id = crate::ui::id(format!("devw-net-{}", wf.ssid));
            let sub = if wf.active { t("подключено").to_string() }
                      else { [crate::qs::band(wf.freq).to_string(), if wf.secure { wf.security.clone() } else { t("открытая").to_string() }].join(" · ") };
            let s2 = wf.ssid.clone();
            list.push(tile(th, &hov, sz, lw, id, "wifi", &wf.ssid, &sub, &format!("{}%", wf.signal), sel == wf.ssid, wf.active, false, move || net_select(s2.clone())));
            list.push(Box::new(gap(1.0, 4.0)));
        }
    }
    if n.nets.is_empty() && n.wired.is_empty() {
        list.push(Box::new(Rectangle::new().width(Parent).height(80.0).align_child(Center, Center)
            .child(label(if n.enabled { t("сетей не видно") } else { t("Wi-Fi выключен") }, 13.0, th.text_dim.c()))));
    }
    list.push(Box::new(gap(1.0, 6.0)));
    list.push(tile(th, &hov, sz, lw, "devw-net-new", "plus", t("новая сеть"), t("в том числе скрытая"), "", sel == NEW, false, false, || net_select(NEW.to_string())));
    let pad = sz.pad();
    let head_h = sz.pill() + pad;
    let side = Column::new(children![
        parts::heading_pill(th, sz, t("Сеть")),
        gap(1.0, pad),
        ScrollArea::new("devw-net-list", Column::new(list).width(Parent)).width(Parent).height(h - 2.0 * pad - head_h),
    ]).width(Parent);
    let sidebar = parts::zone(th, sz, f.side_w, h, false, side);

    // ── справа: страница выбранного / right: the chosen one's page ──
    let pw = f.pw;
    let body: Rectangle = if sel == NEW {
        new_net_page(th, &hov, sz, pw, f.body_h)
    } else if let Some(dev) = sel.strip_prefix(WIRE) {
        match n.wired.iter().find(|x| x.dev == dev) {
            Some(wd) => wired_page(th, &hov, sz, pw, f.body_h, wd),
            None => page("devw-net-page", pw, f.body_h, vec![]),
        }
    } else {
        match n.nets.iter().find(|x| x.ssid == sel) {
            Some(wf) => net_page(th, &hov, sz, pw, f.body_h, wf, &n),
            None => page("devw-net-page", pw, f.body_h, vec![Box::new(label(t("выбери сеть слева"), 14.0, th.text_dim.c()))]),
        }
    };

    // ── строка состояния / the status bar ──
    let (state, sub) = match (&cur, net::wired_up(&n)) {
        (Some(c), _) => (format!("{} {}", t("подключено к"), c.ssid), [n.cur_ip.clone(), crate::qs::band(c.freq).to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")),
        (None, Some(wd)) => (t("подключено по проводу").to_string(), wd.dev.clone()),
        (None, None) => (if n.enabled { net::not_connected(&n) } else { t("Wi-Fi выключен").to_string() }, String::new()),
    };
    let right = if cur.is_some() || net::wired_up(&n).is_some() {
        vec![stat(th, "arrow_down", net::rate(rx)), Box::new(gap(14.0, 1.0)), stat(th, "arrow_up", net::rate(tx))]
    } else { Vec::new() };
    let st = status(th, sz, w - f.side_w - sz.margins().0 - sz.margins().1, f.status_h, cur.is_some(), &state, &sub, right, "devw-wifi-sw", n.enabled, net::toggle);
    drop(n);
    drop(hov);
    assemble(th, &f, w, h, sidebar, body, st)
}

fn set_net_tab(i: usize) {
    NET_TAB.with(|c| c.set(i));
    crate::theme::touch();
}

fn net_page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, wf: &net::Wifi, n: &Net) -> Rectangle {
    let ssid = wf.ssid.clone();
    let sub = if wf.active { t("подключено").to_string() } else if wf.saved { t("сохранена").to_string() } else { t("рядом").to_string() };
    let mut acts: Vec<(Box<dyn Widget>, f32)> = Vec::new();
    let w1 = wf.clone();
    let main_txt = if wf.active { t("отключиться") } else { t("подключиться") };
    acts.push(action(th, hov, sz, "devw-net-go", if wf.active { "close" } else { "wifi" }, main_txt, true, false, move || net::choose(&w1)));
    if wf.saved {
        let s = ssid.clone();
        acts.push(action(th, hov, sz, "devw-net-forget", "bin", t("забыть"), false, true, move || { net::forget(&s); NET_SEL.with(|x| *x.borrow_mut() = None); }));
    }
    let (heading, _) = parts::page_heading(th, sz, w - 12.0, &wf.ssid, &sub, Some(actions_box(sz, acts)));
    let mut list: Vec<Box<dyn Widget>> = vec![Box::new(heading)];
    let info = if n.info_for == ssid { n.info.clone() } else { net::Info::default() };

    // ненужное несохранённой сети прячем: у неё только «Wi-Fi» / what an unsaved network doesn't need is hidden: it has only "Wi-Fi"
    let names: Vec<&str> = if wf.saved { vec![t("Общее"), "Wi-Fi", t("Защита"), "IPv4", "IPv6"] } else { vec!["Wi-Fi"] };
    let tab = if wf.saved { NET_TAB.with(Cell::get).min(names.len() - 1) } else { 0 };
    list.push(Box::new(tabs(th, hov, sz, w - 12.0, &names, tab, set_net_tab)));
    list.push(Box::new(gap(1.0, 14.0)));
    let mut r = Rows::page(th, hov, sz, w - 12.0);
    let s = |x: &str| x.to_string();
    match (wf.saved, tab) {
        (true, 0) => {
            r.head(t("подключение"), "wifi");
            let (a, b, c) = (s(&ssid), s(&ssid), s(&ssid));
            let auto = info.autoconnect;
            r.switch_fn(t("Подключаться автоматически"), t("когда сеть рядом"), auto, move || net::set_autoconnect(&a, !auto));
            let first = info.auto;
            r.switch_fn(t("Подключаться первой"), t("если рядом несколько сохранённых — эта главнее"), first, move || net::set_default(&b, !first));
            let met = info.metered;
            r.switch_fn(t("Лимитная"), t("программы будут экономить трафик: без больших обновлений в фоне"), met, move || net::set_metered(&c, !met));
        }
        (false, _) | (true, 1) => {
            r.head(t("точка доступа"), "wifi");
            kv(&mut r, th, t("Имя сети (SSID)"), &wf.ssid);
            kv(&mut r, th, t("Сигнал"), &format!("{}%", wf.signal));
            kv(&mut r, th, t("Диапазон"), &format!("{} · {} {}", crate::qs::band(wf.freq), wf.freq, t("МГц")));
            if wf.rate > 0 {
                kv(&mut r, th, t("Скорость канала"), &format!("{} {}", wf.rate, t("Мбит/с")));
            }
            kv(&mut r, th, t("Защита"), if wf.secure { &wf.security } else { t("открытая") });
            if wf.saved {
                r.head(t("адаптер"), "memory");
                if !info.mac.is_empty() {
                    kv(&mut r, th, t("MAC-адрес адаптера"), &info.mac);
                }
                let m = s(&ssid);
                let rnd = info.random_mac;
                r.switch_fn(t("Случайный MAC-адрес"), t("для этой сети адаптер представляется каждый раз по-новому"), rnd, move || net::set_random_mac(&m, !rnd));
            } else if wf.secure {
                r.head(t("подключиться"), "key");
                let s2 = s(&ssid);
                r.input_fn(t("Пароль"), t("Enter — подключиться"), "devw-net-pw", "", t("пароль сети"), move |pw| net::connect(&s2, &pw));
            }
        }
        (true, 2) => {
            r.head(t("защита"), "key");
            kv(&mut r, th, t("Тип"), if info.security.is_empty() { t("открытая") } else { &info.security });
            match &n.secret {
                Some((pw, qr)) if n.info_for == ssid => {
                    kv(&mut r, th, t("Пароль"), if pw.is_empty() { "—" } else { pw });
                    if !qr.is_empty() {
                        let qr = qr.clone();
                        let side = 180.0;
                        let (row, rh) = r.row(t("QR для телефона"), t("наведи камеру — телефон подключится сам"),
                            Box::new(Rectangle::new().width(side).height(side).radius(12.0).fill(amane::Image::contain(qr))), side);
                        r.push((row, rh.max(side + 24.0)));
                    }
                }
                _ => {
                    let s2 = s(&ssid);
                    r.button(t("Пароль и QR"), t("показать сохранённый пароль и QR-код для телефона"), "devw-net-reveal", "eye", t("показать"), move || net::reveal(&s2));
                }
            }
            let s3 = s(&ssid);
            r.input_fn(t("Новый пароль"), t("Enter — сохранить и переподключиться"), "devw-net-newpw", "", t("пароль сети"), move |pw| net::connect(&s3, &pw));
        }
        (true, 3) => {
            r.head("IPv4", "public");
            let manual = info.ip4_method == "manual";
            let (a, b) = (s(&ssid), s(&ssid));
            r.chips_fn(t("Способ"), t("автоматически — адрес выдаёт роутер (DHCP)"), "devw-ip4-m", if manual { "manual" } else { "auto" },
                &[("auto".into(), t("автоматически").into()), ("manual".into(), t("вручную").into())],
                move |v| if v == "auto" { net::set_ipv4(&a, None) } else {
                    let addr = TextInput::text("devw-ip4-addr");
                    let gw = TextInput::text("devw-ip4-gw");
                    if !addr.trim().is_empty() { net::set_ipv4(&a, Some((addr.trim(), gw.trim()))) } else { net::set_ipv4(&a, Some(("192.168.1.50/24", ""))) }
                });
            if manual {
                let (c, d) = (s(&ssid), s(&ssid));
                r.input_fn(t("Адрес"), t("с маской, например 192.168.1.50/24; Enter — применить"), "devw-ip4-addr", &info.ip4_addr, "192.168.1.50/24",
                    move |v| net::set_ipv4(&c, Some((v.trim(), TextInput::text("devw-ip4-gw").trim()))));
                r.input_fn(t("Шлюз"), t("обычно адрес роутера; Enter — применить"), "devw-ip4-gw", &info.ip4_gw, "192.168.1.1",
                    move |v| net::set_ipv4(&d, Some((TextInput::text("devw-ip4-addr").trim(), v.trim()))));
            }
            let _ = &b;
            r.input_fn("DNS", t("свои через пробел; пусто — от роутера; Enter — применить"), "devw-ip4-dns", &info.dns, "1.1.1.1 8.8.8.8",
                move |v| net::set_dns(&b, &v));
            if info.active {
                r.head(t("сейчас"), "info");
                kv(&mut r, th, t("Адрес"), if info.ip.is_empty() { "—" } else { &info.ip });
                kv(&mut r, th, t("Шлюз"), if info.gateway.is_empty() { "—" } else { &info.gateway });
                kv(&mut r, th, "DNS", if info.cur_dns.is_empty() { "—" } else { &info.cur_dns });
            }
        }
        (true, _) => {
            r.head("IPv6", "public");
            let off = info.ip6_method == "disabled" || info.ip6_method == "ignore";
            let a = s(&ssid);
            r.chips_fn(t("Способ"), t("выключи, если с IPv6 что-то тормозит или провайдер его не даёт"), "devw-ip6-m", if off { "disabled" } else { "auto" },
                &[("auto".into(), t("автоматически").into()), ("disabled".into(), t("выключен").into())],
                move |v| net::set_ipv6(&a, &v));
            if info.active && !info.ip6.is_empty() {
                kv(&mut r, th, t("Адрес"), &info.ip6);
            }
        }
    }
    list.extend(r.finish());
    page("devw-net-page", w, h, list)
}

fn new_net_page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32) -> Rectangle {
    let (heading, _) = parts::page_heading(th, sz, w - 12.0, t("Новая сеть"), t("по имени — в том числе скрытая"), None);
    let mut list: Vec<Box<dyn Widget>> = vec![Box::new(heading), Box::new(gap(1.0, 14.0))];
    let mut r = Rows::page(th, hov, sz, w - 12.0);
    r.head(t("сеть"), "wifi");
    r.input_fn(t("Имя сети (SSID)"), t("как называется сеть"), "devw-new-ssid", "", "SSID", |_| {});
    r.input_fn(t("Пароль"), t("если есть"), "devw-new-pw", "", t("пароль сети"), |_| {});
    let hidden = NEW_HIDDEN.with(Cell::get);
    r.switch_fn(t("Скрытая сеть"), t("не показывает своё имя — её ищут по нему"), hidden, move || { NEW_HIDDEN.with(|c| c.set(!hidden)); crate::theme::touch(); });
    r.button(t("Подключиться"), t("сеть сохранится и появится в списке"), "devw-new-go", "wifi", t("подключиться"), || {
        let ssid = TextInput::text("devw-new-ssid");
        if ssid.trim().is_empty() {
            return;
        }
        net::add(ssid.trim(), &TextInput::text("devw-new-pw"), NEW_HIDDEN.with(Cell::get));
        NET_SEL.with(|x| *x.borrow_mut() = Some(ssid.trim().to_string()));
    });
    list.extend(r.finish());
    page("devw-net-page", w, h, list)
}

fn wired_page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, wd: &net::Wired) -> Rectangle {
    let up = wd.state == "connected";
    let w1 = wd.clone();
    let act = action(th, hov, sz, "devw-wire-go", if up { "close" } else { "ethernet" }, if up { t("отключить") } else { t("подключить") }, true, false, move || net::toggle_wired(&w1));
    let title = if wd.con.is_empty() { wd.dev.clone() } else { wd.con.clone() };
    let kind = match wd.kind.as_str() { "gsm" => t("мобильная сеть"), "usb" => t("USB-модем"), _ => t("кабель") };
    let (heading, _) = parts::page_heading(th, sz, w - 12.0, &title, kind, Some(actions_box(sz, vec![act])));
    let mut list: Vec<Box<dyn Widget>> = vec![Box::new(heading), Box::new(gap(1.0, 14.0))];
    let mut r = Rows::page(th, hov, sz, w - 12.0);
    r.head(t("подключение"), "ethernet");
    kv(&mut r, th, t("Устройство"), &wd.dev);
    kv(&mut r, th, t("Состояние"), &wd.state);
    if !wd.con.is_empty() {
        kv(&mut r, th, t("Профиль"), &wd.con);
    }
    list.extend(r.finish());
    page("devw-net-page", w, h, list)
}

// ─── Bluetooth ───

pub fn bt_view(th: &Theme, w: f32, h: f32) -> Rectangle {
    let f = frame(w, h);
    let sz = f.sz;
    let hov = Hover::read();
    let b = Bt::read();
    let sel = BT_SEL.with(|s| s.borrow().clone())
        .or_else(|| (!b.info_for.is_empty()).then(|| b.info_for.clone()))
        .or_else(|| bt::main_device(&b).map(|d| d.mac.clone()))
        .or_else(|| b.devices.first().map(|d| d.mac.clone()))
        .unwrap_or_default();

    let lw = f.side_w - 2.0 * sz.pad();
    let mut list: Vec<Box<dyn Widget>> = Vec::new();
    if !b.present {
        list.push(Box::new(Rectangle::new().width(Parent).height(80.0).align_child(Center, Center).child(label(t("адаптера нет"), 13.0, th.text_dim.c()))));
    }
    if !b.devices.is_empty() {
        list.push(caption(th, t("мои устройства")));
        for d in &b.devices {
            let id = crate::ui::id(format!("devw-bt-{}", d.mac));
            let sub = match (d.connected, d.battery) {
                (true, Some(p)) => format!("{} · {p}%", t("подключено")),
                (true, None) => t("подключено").to_string(),
                _ => t("не подключено").to_string(),
            };
            let m = d.mac.clone();
            list.push(tile(th, &hov, sz, lw, id, bt::kind_glyph(&d.kind), &bt::display_name(d), &sub, "", sel == d.mac, d.connected, !b.powered, move || bt_select(m.clone())));
            list.push(Box::new(gap(1.0, 4.0)));
        }
    }
    if !b.found.is_empty() {
        list.push(caption(th, t("найдено рядом")));
        for d in &b.found {
            let id = crate::ui::id(format!("devw-btf-{}", d.mac));
            let m = d.mac.clone();
            list.push(tile(th, &hov, sz, lw, id, bt::kind_glyph(&d.kind), &bt::display_name(d), t("можно сопрячь"), "", sel == d.mac, false, false, move || bt_select(m.clone())));
            list.push(Box::new(gap(1.0, 4.0)));
        }
    }
    list.push(Box::new(gap(1.0, 6.0)));
    list.push(tile(th, &hov, sz, lw, "devw-bt-scan", "search", if b.scanning { t("ищу устройства…") } else { t("найти устройства") },
        t("переведи устройство в режим сопряжения"), "", false, b.scanning, !b.powered, bt::scan));
    let pad = sz.pad();
    let side = Column::new(children![
        parts::heading_pill(th, sz, "Bluetooth"),
        gap(1.0, pad),
        ScrollArea::new("devw-bt-list", Column::new(list).width(Parent)).width(Parent).height(h - 2.0 * pad - sz.pill() - pad),
    ]).width(Parent);
    let sidebar = parts::zone(th, sz, f.side_w, h, false, side);

    let pw = f.pw;
    let dev = b.devices.iter().find(|d| d.mac == sel).cloned().map(|d| (d, true))
        .or_else(|| b.found.iter().find(|d| d.mac == sel).cloned().map(|d| (d, false)));
    let body = match dev {
        Some((d, paired)) => bt_page(th, &hov, sz, pw, f.body_h, &d, paired, &b),
        None => page("devw-bt-page", pw, f.body_h, vec![Box::new(label(t("выбери устройство слева"), 14.0, th.text_dim.c()))]),
    };

    let conn = bt::connected(&b);
    let state = if !b.present { t("адаптера нет").to_string() } else if !b.powered { t("Bluetooth выключен").to_string() }
                else if conn.is_empty() { t("включён, ничего не подключено").to_string() } else { format!("{} {}", t("подключено:"), conn.len()) };
    let sub = conn.iter().map(|d| bt::display_name(d)).collect::<Vec<_>>().join(" · ");
    let st = status(th, sz, w - f.side_w - sz.margins().0 - sz.margins().1, f.status_h, !conn.is_empty(), &state, &sub, Vec::new(), "devw-bt-sw", b.powered, bt::toggle);
    drop(b);
    drop(hov);
    assemble(th, &f, w, h, sidebar, body, st)
}

#[allow(clippy::too_many_arguments)]
fn bt_page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, d: &bt::Device, paired: bool, b: &Bt) -> Rectangle {
    let name = bt::display_name(d);
    let kind = match bt::kind_glyph(&d.kind) {
        "headphones" => t("наушники или колонка"),
        "mouse" => t("мышь"),
        "keyboard" => t("клавиатура"),
        "sports_esports" => t("геймпад"),
        "phone" => t("телефон"),
        "laptop" => t("компьютер"),
        _ => t("устройство"),
    };
    let busy = b.busy == d.mac;
    let mut acts: Vec<(Box<dyn Widget>, f32)> = Vec::new();
    if paired {
        let d1 = d.clone();
        let txt = if busy { t("подожди…") } else if d.connected { t("отключить") } else { t("подключить") };
        acts.push(action(th, hov, sz, "devw-bt-go", if d.connected { "close" } else { "bluetooth" }, txt, true, false, move || bt::choose(&d1)));
        let m = d.mac.clone();
        acts.push(action(th, hov, sz, "devw-bt-forget", "bin", t("забыть"), false, true, move || { bt::forget(&m); BT_SEL.with(|x| *x.borrow_mut() = None); }));
    } else {
        let m = d.mac.clone();
        acts.push(action(th, hov, sz, "devw-bt-pair", "bluetooth", if busy { t("подожди…") } else { t("сопрячь") }, true, false, move || bt::pair(&m)));
    }
    let sub = if d.connected { format!("{kind} · {}", t("подключено")) } else { kind.to_string() };
    let (heading, _) = parts::page_heading(th, sz, w - 12.0, &name, &sub, Some(actions_box(sz, acts)));
    let mut list: Vec<Box<dyn Widget>> = vec![Box::new(heading), Box::new(gap(1.0, 14.0))];
    let info = if b.info_for == d.mac { b.info.clone() } else { bt::Info::default() };
    let mut r = Rows::page(th, hov, sz, w - 12.0);
    if paired {
        r.head(t("устройство"), bt::kind_glyph(&d.kind));
        let (m1, m2, m3) = (d.mac.clone(), d.mac.clone(), d.mac.clone());
        let tr = info.trusted;
        r.switch_fn(t("Доверять"), t("подключается само, когда рядом и включено"), tr, move || bt::trust(&m1, !tr));
        let bl = info.blocked;
        r.switch_fn(t("Заблокировать"), t("не подключится, даже если попросит, пока не разблокируешь"), bl, move || bt::block(&m2, !bl));
        r.input_fn(t("Своё имя"), t("как устройство называется здесь; Enter — сохранить"), "devw-bt-name", &name, &name, move |v| if !v.trim().is_empty() { bt::rename(&m3, v.trim()) });
    }
    r.head(t("сведения"), "info");
    kv(&mut r, th, t("Адрес"), &d.mac);
    kv(&mut r, th, t("Тип"), kind);
    if let Some(p) = d.battery.or(info.battery) {
        kv(&mut r, th, t("Заряд"), &format!("{p}%"));
    }
    kv(&mut r, th, t("Сопряжено"), if paired { t("да") } else { t("нет") });
    list.extend(r.finish());
    page("devw-bt-page", w, h, list)
}
