// Полноценный менеджер VPN (неко, 13.11): «полноценные менеджеры должны быть функционалом с красивым видом, а не вытянутыми
// мини-менеджерами… для впн — ближе к NekoBox, это совершенно другой формат». Мини-менеджер остаётся телефонным (vpnui.rs), а
// окно устроено как настройки — «квадратная» семья: слева разделы (серверы, подключение, маршруты, DNS, тонкая настройка,
// журнал), справа страница. «Серверы» — таблица выбранной группы (тип, имя, адрес, задержка, трафик) и карточка сервера сбоку;
// внизу — строка состояния с кнопкой «пуск/стоп». Маршруты, DNS и тонкая настройка — те же строки, что в Настройках → VPN
// (settings::vpn_page), чтобы не было двух разных мест с одним и тем же.
// The full VPN manager (neko, 13 Nov): "full managers must be functionality with a beautiful look, not stretched mini-managers…
// for the VPN, closer to NekoBox, it's a completely different format". The mini-manager stays phone-like (vpnui.rs), while the
// window is built like the settings, the "square" family: sections on the left (servers, connection, routes, DNS, fine-tuning,
// log), the page on the right. "Servers" is the open group's table (type, name, address, latency, traffic) with the server's
// card at the side; at the bottom, a status bar with the play/stop button. Routes, DNS and fine-tuning are the same rows as
// Settings → VPN (settings::vpn_page), so there are never two different places for the same thing.

use std::cell::{Cell, RefCell};

use amane::{Button, Center, Column, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, Widget, children};
use serde_json::Value;

use crate::l10n::t;
use crate::parts::{self, Sz};
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{gap, icon, label};
use crate::vpn::{self, Vpn};
use crate::vpnui;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Servers,
    Connect,
    Routes,
    Dns,
    Tune,
    Log,
}

// «Подписки» отдельным разделом больше нет: у каждой группы свои настройки — «⋮» у её вкладки (неко, 15.12, как в Exclave)
// no separate "Subscriptions" section any more: every group has its own settings, the "⋮" on its tab (neko, 15 Dec, as in Exclave)
const TABS: [Tab; 6] = [Tab::Servers, Tab::Connect, Tab::Routes, Tab::Dns, Tab::Tune, Tab::Log];

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Servers => t("Серверы"),
            Tab::Connect => t("Подключение"),
            Tab::Routes => t("Маршруты"),
            Tab::Dns => "DNS",
            Tab::Tune => t("Тонкая настройка"),
            Tab::Log => t("Журнал"),
        }
    }
    fn sub(self) -> &'static str {
        match self {
            Tab::Servers => "",
            Tab::Connect => t("весь трафик или только прокси, порт, восстановление"),
            Tab::Routes => t("что идёт мимо VPN, через него или никуда"),
            Tab::Dns => t("кого спрашивать адреса"),
            Tab::Tune => t("для тех, кто знает, зачем"),
            Tab::Log => t("что говорит ядро"),
        }
    }
    fn glyph(self) -> &'static str {
        match self {
            Tab::Servers => "public",
            Tab::Connect => "vpn",
            Tab::Routes => "list",
            Tab::Dns => "search",
            Tab::Tune => "sliders",
            Tab::Log => "code",
        }
    }
    // часть страницы настроек VPN, которую показывает раздел / the part of the VPN settings page the section shows
    fn part(self) -> Option<&'static str> {
        match self {
            Tab::Connect => Some("connect"),
            Tab::Routes => Some("routes"),
            Tab::Dns => Some("dns"),
            Tab::Tune => Some("tune"),
            _ => None,
        }
    }
}

thread_local! {
    static TAB: Cell<usize> = const { Cell::new(0) };
    // сервер в карточке сбоку: (группа, номер); пусто — выбранный для подключения / the server in the side card: (group,
    // index); empty means the one chosen for connecting
    static DETAIL: RefCell<Option<(String, usize)>> = const { RefCell::new(None) };
    // открытые настройки группы (вместо карточки сервера) / the open group settings (in place of the server's card)
    static GROUP_EDIT: RefCell<Option<String>> = const { RefCell::new(None) };
    // быстрый журнал над строкой состояния (как в NekoBox) / the quick log above the status bar (as in NekoBox)
    static QUICK_LOG: Cell<bool> = const { Cell::new(false) };
    // перетаскивание сервера на вкладку группы (неко, 15.12) / dragging a server onto a group tab (neko, 15 Dec)
    static WIN_PTR: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    static PAGE_ORIGIN: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    static TAB_RECTS: RefCell<Vec<(String, f32, f32, f32, f32)>> = const { RefCell::new(Vec::new()) };
    static DRAG: RefCell<Option<Drag>> = const { RefCell::new(None) };
    static SUCK: RefCell<Option<Suck>> = const { RefCell::new(None) };
    static JUST_DRAGGED: Cell<bool> = const { Cell::new(false) };
}

// сервер в руке: откуда взят, за какую точку, где сейчас курсор (в координатах окна) / a server in hand: where it came from,
// the point it's held by, where the pointer is now (in window coordinates)
struct Drag {
    gid: String,
    i: usize,
    name: String,
    glyph: &'static str,
    grab: (f32, f32),
    origin: (f32, f32),
    size: (f32, f32),
    at: (f32, f32),
    active: Option<std::time::Instant>,
}

// «засасывание» во вкладку после броска / being "sucked" into the tab after the drop
struct Suck {
    glyph: &'static str,
    from: (f32, f32, f32),
    to: (f32, f32),
    start: std::time::Instant,
}

const SHRINK_MS: f32 = 220.0;
const SUCK_MS: f32 = 280.0;

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

// вкладка под курсором, пока сервер в руке / the tab under the pointer while a server is in hand
fn tab_at(x: f32, y: f32) -> Option<(String, f32, f32)> {
    TAB_RECTS.with(|t| t.borrow().iter().find(|(_, x0, y0, x1, y1)| x >= *x0 && x <= *x1 && y >= *y0 - 6.0 && y <= *y1 + 6.0)
        .map(|(g, x0, y0, x1, y1)| (g.clone(), (x0 + x1) / 2.0, (y0 + y1) / 2.0)))
}

fn drag_hover_tab() -> Option<String> {
    DRAG.with(|d| d.borrow().as_ref().filter(|d| d.active.is_some()).and_then(|d| tab_at(d.at.0, d.at.1)).map(|t| t.0))
}

fn drag_move(gid: &str, i: usize, name: &str, glyph: &'static str, size: (f32, f32), p: amane::Point) {
    DRAG.with(|d| {
        let mut d = d.borrow_mut();
        let st = d.get_or_insert_with(|| {
            // новое нажатие: прошлый бросок уже не глушит щелчки / a new press: the last drop no longer swallows clicks
            JUST_DRAGGED.with(|c| c.set(false));
            let (wx, wy) = WIN_PTR.with(Cell::get);
            Drag { gid: gid.to_string(), i, name: name.to_string(), glyph, grab: (p.x, p.y), origin: (wx - p.x, wy - p.y), size,
                   at: (wx, wy), active: None }
        });
        st.at = (st.origin.0 + p.x, st.origin.1 + p.y);
        // дрожь руки — ещё не перетаскивание / a shaky hand isn't a drag yet
        if st.active.is_none() && ((p.x - st.grab.0).powi(2) + (p.y - st.grab.1).powi(2)).sqrt() > 7.0 {
            st.active = Some(std::time::Instant::now());
        }
    });
    amane::request_frame();
}

fn drag_end() {
    let Some(d) = DRAG.with(|d| d.borrow_mut().take()) else { return };
    let Some(started) = d.active else { return };
    JUST_DRAGGED.with(|c| c.set(true));
    if let Some((to, tx, ty)) = tab_at(d.at.0, d.at.1) {
        if to != d.gid && vpn::move_node(&d.gid, d.i, &to) {
            let k = ease(started.elapsed().as_secs_f32() * 1000.0 / SHRINK_MS);
            let side = d.size.1;
            let (gx, gy) = (d.grab.0 + (side / 2.0 - d.grab.0) * k, d.grab.1 + (side / 2.0 - d.grab.1) * k);
            SUCK.with(|s| *s.borrow_mut() = Some(Suck { glyph: d.glyph, from: (d.at.0 - gx, d.at.1 - gy, side), to: (tx, ty), start: std::time::Instant::now() }));
            DETAIL.with(|x| *x.borrow_mut() = None);
            crate::toast::show("info", format!("{} «{}»", t("перенесён:"), d.name), std::time::Duration::from_millis(1400));
        }
    }
    crate::theme::touch();
}

// плашка в руке: строка сервера стягивается в квадратик со значком; после броска — улетает во вкладку и тает
// the plate in hand: the server's row shrinks into a little square with the icon; after the drop it flies into the tab and melts
fn drag_overlay(th: &Theme, sz: Sz) -> Option<Rectangle> {
    let plate = |w: f32, h: f32, r: f32, glyph: &'static str, name: Option<(String, f32)>, hot: bool| -> Rectangle {
        let mut row: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(h).height(h).align_child(Center, Center)
            .child(icon(glyph, (h * 0.42).round(), th.text.c())))];
        if let Some((n, a)) = name {
            row.push(Box::new(Rectangle::new().width((w - h).max(0.0)).height(h).clip().align_child(amane::Start, Center)
                .child(label(n, 14.5, th.text.a(a)).weight(amane::Weight::Bold))));
        }
        Rectangle::new().width(w).height(h).radius(crate::parts::own(r)).fill(if hot { th.quiet() } else { th.surface_hi.c() })
            .border(1.0, th.line.c()).shadow(amane::Shadow::drop("#000000").opacity(0.45).blur(18.0).offset(0.0, 6.0))
            .clip().child(Row::new(row).align(Center))
    };
    if let Some(sk) = SUCK.with(|s| s.borrow().as_ref().map(|s| (s.glyph, s.from, s.to, s.start))) {
        let (glyph, (fx, fy, side), (tx, ty), start) = sk;
        let t = start.elapsed().as_secs_f32() * 1000.0 / SUCK_MS;
        if t >= 1.0 {
            SUCK.with(|s| *s.borrow_mut() = None);
            return None;
        }
        amane::request_frame();
        let e = t * t;
        let k = 1.0 - 0.85 * e;
        let d = (side * k).max(2.0);
        let (cx, cy) = (fx + side / 2.0 + (tx - fx - side / 2.0) * e, fy + side / 2.0 + (ty - fy - side / 2.0) * e);
        return Some(plate(d, d, d * 0.28, glyph, None, true).opacity(1.0 - e * e).translate(cx - d / 2.0, cy - d / 2.0));
    }
    let (name, glyph, grab, size, at, started) = DRAG.with(|d| d.borrow().as_ref()
        .and_then(|d| d.active.map(|a| (d.name.clone(), d.glyph, d.grab, d.size, d.at, a))))?;
    let k = ease(started.elapsed().as_secs_f32() * 1000.0 / SHRINK_MS);
    if k < 1.0 {
        amane::request_frame();
    }
    let hot = drag_hover_tab().is_some();
    let side = size.1 * if hot { 0.86 } else { 1.0 };
    let w = size.0 + (side - size.0) * k;
    let (gx, gy) = (grab.0 + (side / 2.0 - grab.0) * k, grab.1 + (side / 2.0 - grab.1) * k);
    let r = sz.tile_r() + (side * 0.28 - sz.tile_r()) * k;
    Some(plate(w, side, r, glyph, Some((name, 1.0 - k)), hot).translate(at.0 - gx, at.1 - gy))
}

fn edit_group(gid: Option<String>) {
    GROUP_EDIT.with(|g| *g.borrow_mut() = gid);
    crate::theme::touch();
}

fn toggle_quick_log() {
    QUICK_LOG.with(|c| c.set(!c.get()));
    crate::theme::touch();
}

// меню группы: сначала «настроить группу», потом её действия / the group's menu: "configure group" first, then its actions
fn group_menu(g: &Value) {
    let gid = s(g, "id").to_string();
    let mut items = vec![crate::menu::item("settings", t("настроить группу"), move || edit_group(Some(gid.clone()))), crate::menu::sep()];
    items.extend(vpnui::more_items(g));
    crate::menu::open(items, crate::barpop::pointer_anchor());
}

// цвет задержки: быстро — акцент, терпимо — текст, медленно и недоступно — тревожный / the latency's colour: fast is the accent,
// bearable the text, slow and unreachable the danger colour
fn ping_color(th: &Theme, n: &Value) -> amane::Color {
    match n.get("ping").and_then(Value::as_i64) {
        None => th.text_dim.c(),
        Some(p) if p < 0 => th.danger.c(),
        Some(p) if p < 200 => th.accent.c(),
        Some(p) if p < 500 => th.text.c(),
        Some(_) => th.danger.c(),
    }
}

fn set_tab(i: usize) {
    TAB.with(|c| c.set(i));
    crate::theme::touch();
}

fn set_detail(gid: String, i: usize) {
    DETAIL.with(|d| *d.borrow_mut() = Some((gid, i)));
    crate::theme::touch();
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

fn ping_text(n: &Value) -> String {
    match n.get("ping").and_then(Value::as_i64) {
        None => "—".to_string(),
        Some(p) if p < 0 => t("недоступен").to_string(),
        Some(p) => format!("{p} {}", t("мс")),
    }
}

fn traffic_text(n: &Value) -> String {
    match (n.pointer("/traffic/down").and_then(Value::as_u64), n.pointer("/traffic/up").and_then(Value::as_u64)) {
        (Some(d), Some(u)) if d + u > 0 => format!("↓ {}  ↑ {}", vpnui::bytes(d), vpnui::bytes(u)),
        _ => "—".to_string(),
    }
}

fn proto_text(n: &Value) -> String {
    match s(n, "proto") {
        "" => "—".to_string(),
        "chain" => t("цепочка").to_string(),
        "balancer" => t("балансировщик").to_string(),
        "custom" => t("своя").to_string(),
        "ss" => "shadowsocks".to_string(),
        p => p.to_string(),
    }
}

// шифрование строкой: Reality, TLS или пусто / the security as text: Reality, TLS or empty
fn security(n: &Value) -> &'static str {
    if n.pointer("/outbound/tls/reality/enabled").and_then(Value::as_bool) == Some(true) { "Reality" }
    else if n.pointer("/outbound/tls/enabled").and_then(Value::as_bool) == Some(true) { "TLS" } else { "" }
}

fn sized(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(amane::Start, Center).child(child)
}

fn address(n: &Value) -> String {
    let host = s(n, "server");
    let port = n.get("port").and_then(Value::as_u64).unwrap_or(0);
    match (host.is_empty(), port) {
        (true, _) => "—".to_string(),
        (false, 0) => host.to_string(),
        (false, p) => format!("{host}:{p}"),
    }
}

pub fn view(th: &Theme, w: f32, h: f32) -> Rectangle {
    let sz = Sz::of(h);
    let hov = Hover::read();
    let rail = w < 760.0;
    let side_w = if rail { 76.0 } else { sz.side_w(w) };
    let pad = sz.pad();
    let tab = TABS[TAB.with(Cell::get).min(TABS.len() - 1)];

    // ── слева: «VPN» плашкой и разделы — как в настройках / left: "VPN" as a pill and the sections, as in the settings ──
    let mut items: Vec<Box<dyn Widget>> = Vec::new();
    for (i, tb) in TABS.iter().enumerate() {
        let id = crate::ui::id(format!("vpnw-tab-{i}"));
        items.push(Box::new(parts::nav_shaped(th, &hov, sz, id, tb.glyph(), tb.title(), *tb == tab, rail,
            crate::forms::of(crate::forms::Role::SettingsNav), move || set_tab(i))));
    }
    let mut side: Vec<Box<dyn Widget>> = Vec::new();
    if !rail {
        side.push(Box::new(parts::heading_pill(th, sz, "VPN")));
        side.push(Box::new(gap(1.0, pad)));
    }
    side.push(Box::new(Column::new(items).gap(sz.item_gap()).width(Parent)));
    let sidebar = parts::zone(th, sz, side_w, h, rail, Column::new(side).width(Parent));

    // ── справа: страница и строка состояния / right: the page and the status bar ──
    let (cl, cr) = sz.margins();
    let rw = w - side_w;
    let cw = rw - cl - cr;
    let top = sz.top();
    let status_h = (sz.ctl() * 1.8).round();
    let body_h = h - top - status_h - 2.0 * pad;
    // карточка сервера — справа на всех вкладках (неко: «так хотя бы места свободного будет поменьше, да и красивее»); в узком
    // окне её нет / the server's card sits on the right on every tab (neko: "at least there'll be less empty room, and it's
    // prettier"); a narrow window has none
    let editing = GROUP_EDIT.with(|g| g.borrow().clone())
        .filter(|gid| vpn::groups(&Vpn::read().st).iter().any(|g| s(g, "id") == gid.as_str()));
    // настройки группы шире карточки сервера: строкам нужно место под поля / the group settings are wider than the server's
    // card: the rows need room for their fields
    let card_w = if cw < 900.0 { 0.0 } else if editing.is_some() { (cw * 0.42).clamp(420.0, 560.0) } else { (cw * 0.28).clamp(300.0, 400.0) };
    let pw = if card_w > 0.0 { cw - card_w - 20.0 } else { cw };
    let body: Rectangle = match tab {
        Tab::Servers => {
            PAGE_ORIGIN.with(|c| c.set((side_w + cl, top)));
            servers(th, &hov, sz, pw, body_h, card_w > 0.0)
        }
        Tab::Log => log_page(th, &hov, sz, pw, body_h),
        other => {
            let mut list: Vec<Box<dyn Widget>> = vec![Box::new(parts::page_heading(th, sz, pw - 12.0, other.title(), other.sub(), None).0),
                Box::new(gap(1.0, 14.0))];
            list.extend(crate::settings::vpn_page(th, &hov, sz, pw - 12.0, other.part().unwrap_or("connect")));
            list.push(Box::new(gap(1.0, 24.0)));
            Rectangle::new().width(pw).height(body_h)
                .child(ScrollArea::new("vpnw-page", Column::new(list).width(Parent)).width(Parent).height(body_h))
        }
    };
    let upper: Box<dyn Widget> = if let (Some(gid), true) = (&editing, card_w > 0.0) {
        let panel = group_panel(th, &hov, sz, card_w, body_h, gid);
        Box::new(Row::new(children![body, gap(20.0, 1.0), panel]).height(body_h))
    } else if let (Some(gid), Tab::Servers) = (&editing, tab) {
        // узкое окно: настройки группы на месте страницы / a narrow window: the group settings in place of the page
        Box::new(group_panel(th, &hov, sz, pw, body_h, gid))
    } else if card_w > 0.0 {
        let card = {
            let v = Vpn::read();
            let groups = vpn::groups(&v.st);
            let sel_gid = s(&v.st, "selGroup").to_string();
            let sel_i = v.st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
            let node = detail_node(&groups, &sel_gid, sel_i);
            server_card(th, &hov, sz, card_w, body_h, node, &groups, &sel_gid, sel_i, v.running)
        };
        Box::new(Row::new(children![body, gap(20.0, 1.0), card]).height(body_h))
    } else {
        Box::new(body)
    };
    let status = status_bar(th, &hov, sz, cw, status_h);
    // быстрый журнал выезжает над строкой состояния поверх страницы / the quick log slides up over the page above the status bar
    let qk = crate::motion::morph_soft("vpnw-qlog", QUICK_LOG.with(Cell::get) && tab != Tab::Log).clamp(0.0, 1.0);
    let upper: Box<dyn Widget> = if qk > 0.01 {
        let lh = (body_h * 0.42).clamp(160.0, 320.0) * qk;
        Box::new(Rectangle::new().width(cw).height(body_h).child(amane::Stack::new(vec![
            upper,
            Box::new(Rectangle::new().width(cw).height(lh).translate(0.0, body_h - lh).clip().child(quick_log(th, &hov, sz, cw, lh))),
        ])))
    } else {
        upper
    };
    let right = Rectangle::new().width(rw).height(h).padding(Padding { top, right: cr, bottom: pad, left: cl })
        .child(Column::new(children![upper, gap(1.0, pad), status]).width(Parent));
    drop(hov);
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Row::new(children![sidebar, right]))];
    if let Some(o) = drag_overlay(th, sz) {
        layers.push(Box::new(o));
    }
    // где курсор в окне — для перетаскивания / where the pointer is in the window, for dragging
    Rectangle::new().width(w).height(h).on_move(|p| WIN_PTR.with(|c| c.set((p.x, p.y)))).child(amane::Stack::new(layers))
}

// ── серверы: заголовок с действиями, вкладки групп, таблица и карточка сервера ──
// ── servers: the heading with actions, the group tabs, the table and the server's card ──
// сервер для карточки: тот, что выбран в таблице, иначе выбранный для подключения / the server for the card: the one picked in the
// table, else the one chosen for connecting
fn detail_node(groups: &[Value], sel_gid: &str, sel_i: i64) -> Option<(String, usize, Value)> {
    let find = |dg: &str, di: usize| groups.iter().find(|g| s(g, "id") == dg)
        .and_then(|g| g.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(di)).cloned();
    DETAIL.with(|d| d.borrow().clone()).and_then(|(dg, di)| find(&dg, di).map(|n| (dg, di, n)))
        .or_else(|| (sel_i >= 0).then(|| find(sel_gid, sel_i as usize).map(|n| (sel_gid.to_string(), sel_i as usize, n))).flatten())
}

fn servers(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, with_card: bool) -> Rectangle {
    let v = Vpn::read();
    let groups = vpn::groups(&v.st);
    let sel_gid = s(&v.st, "selGroup").to_string();
    let sel_i = v.st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
    let view = vpnui::view_group();
    let g = groups.iter().find(|g| s(g, "id") == view)
        .or_else(|| groups.iter().find(|g| s(g, "id") == sel_gid))
        .or_else(|| groups.first()).cloned();
    let gid = g.as_ref().map(|g| s(g, "id").to_string()).unwrap_or_default();
    let nodes: Vec<Value> = g.as_ref().and_then(|g| g.get("nodes")).and_then(Value::as_array).cloned().unwrap_or_default();
    let total: usize = groups.iter().map(|g| g.get("nodes").and_then(Value::as_array).map(Vec::len).unwrap_or(0)).sum();
    let c = sz.ctl();

    // заголовок: справа — действия над открытой группой / the heading: the open group's actions on the right
    let (g1, g2) = (gid.clone(), gid.clone());
    let pinging = v.pinging == gid && !gid.is_empty();
    let (test, tw) = parts::tonal_btn(th, hov, sz, "vpnw-test", "public", if pinging { t("проверяю…") } else { t("проверить задержку") },
        move || vpn::ping(&g1));
    let (add, aw) = parts::tonal_btn(th, hov, sz, "vpnw-add", "plus", t("добавить"), move || vpnui::add_menu(g2.clone()));
    let acts: Vec<Box<dyn Widget>> = vec![Box::new(test), Box::new(add)];
    let acts_w = tw + aw + 8.0;
    let sub = format!("{} {} · {} {}", t("групп:"), groups.len(), t("серверов:"), total);
    let right = Rectangle::new().width(acts_w).height(c).child(Row::new(acts).gap(8.0).align(Center));
    let (heading, hh) = parts::page_heading(th, sz, w, t("Серверы"), &sub, Some(Box::new(right)));

    // вкладки групп — как в Exclave и M3: подпись, под открытой — полоска акцента, рядом с ней «⋮» с настройками группы и её
    // действиями (неко, 15.12); что не влезло — «ещё N» / the group tabs, as in Exclave and M3: a caption, an accent bar under
    // the open one with a "⋮" next to it for the group's settings and actions (neko, 15 Dec); what doesn't fit goes into "N more"
    let tab_h = (c * 1.1).round();
    let dots = (c * 0.72).round();
    let mut tabs: Vec<Box<dyn Widget>> = Vec::new();
    let mut used = 0.0;
    let reserve = 100.0;
    let mut hidden: Vec<Value> = Vec::new();
    let (ox, oy) = PAGE_ORIGIN.with(Cell::get);
    TAB_RECTS.with(|t| t.borrow_mut().clear());
    let drop_on = drag_hover_tab();
    for gr in &groups {
        let id_s = s(gr, "id").to_string();
        let open = id_s == gid;
        let n = gr.get("nodes").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        let name = s(gr, "name").to_string();
        let count = n.to_string();
        let text_w = crate::ui::text_width(&name, 14.0) + 8.0 + crate::ui::text_width(&count, 12.0);
        let tw = text_w + 28.0 + if open { dots + 4.0 } else { 0.0 };
        if used + tw > w - reserve && !tabs.is_empty() && !open {
            hidden.push(gr.clone());
            continue;
        }
        TAB_RECTS.with(|t| t.borrow_mut().push((id_s.clone(), ox + used, oy + hh, ox + used + tw, oy + hh + tab_h)));
        used += tw;
        let hid = crate::ui::id(format!("vpnw-g-{id_s}"));
        // вкладка, на которую несут сервер, подсвечивается / the tab a server is carried over lights up
        let target = drop_on.as_deref() == Some(id_s.as_str()) && !open;
        let lit = crate::motion::morph_soft(crate::ui::id(format!("vpnw-g-{id_s}-lit")), hov.is(hid) || target).clamp(0.0, 1.0);
        let bar = crate::motion::morph_soft(crate::ui::id(format!("vpnw-g-{id_s}-bar")), open).clamp(0.0, 1.0);
        let ink = if open { th.accent.c() } else { th.text_dim.c() };
        let gr2 = gr.clone();
        let mut inner: Vec<Box<dyn Widget>> = vec![
            Box::new(label(name, 14.0, if open { th.text.c() } else { th.text_dim.c() }).weight(if open { amane::Weight::Bold } else { crate::theme::base_weight() })),
            Box::new(gap(8.0, 1.0)),
            Box::new(label(count, 12.0, ink)),
        ];
        if open {
            let gr3 = gr.clone();
            let did = "vpnw-g-dots";
            inner.push(Box::new(gap(4.0, 1.0)));
            inner.push(Box::new(Rectangle::new().width(dots).height(dots).radius(amane::Full)
                .fill(if hov.is(did) { th.tonal_hi() } else { amane::Color::TRANSPARENT }).cursor(Pointer)
                .on_hover(move |inside| Hover::set(did, inside))
                .on_click(move |_| group_menu(&gr3))
                .align_child(Center, Center).child(icon("more_vert", 16.0, th.text.c()))));
        }
        let line_w = (text_w * bar).round();
        tabs.push(Box::new(Rectangle::new().width(tw).height(tab_h).cursor(Pointer)
            .on_hover(move |inside| Hover::set(hid, inside))
            .on_click(move |b| match b {
                Button::Right => group_menu(&gr2),
                _ => vpnui::set_view(id_s.clone()),
            })
            .child(amane::Stack::new(vec![
                Box::new(Rectangle::new().width(tw).height(tab_h - 4.0).radius(crate::parts::own(12.0))
                    .fill(if target { th.quiet() } else { th.text.a(0.06 * lit) })) as Box<dyn Widget>,
                Box::new(Rectangle::new().width(tw).height(tab_h - 4.0).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 14.0 })
                    .align_child(amane::Start, Center).child(Row::new(inner).align(Center))),
                Box::new(Rectangle::new().width(line_w.max(1.0)).height(3.0).radius(amane::Full).fill(th.accent.a(bar))
                    .translate(14.0 + (text_w - line_w) / 2.0, tab_h - 3.0)),
            ]))));
    }
    if !hidden.is_empty() {
        let text = format!("{} {}", t("ещё"), hidden.len());
        let tw = crate::ui::text_width(&text, 13.0) + 40.0;
        let hid = "vpnw-g-more";
        tabs.push(Box::new(Rectangle::new().width(tw).height(tab_h - 4.0).radius(crate::parts::own(12.0))
            .fill(if hov.is(hid) { th.tonal_hi() } else { amane::Color::TRANSPARENT }).cursor(Pointer)
            .on_hover(move |inside| Hover::set(hid, inside))
            .on_click(move |_| {
                let items = hidden.iter().map(|g| {
                    let id = s(g, "id").to_string();
                    crate::menu::item("folder", s(g, "name").to_string(), move || vpnui::set_view(id.clone()))
                }).collect();
                crate::menu::open(items, crate::barpop::pointer_anchor());
            })
            .align_child(Center, Center)
            .child(Row::new(children![label(text, 13.0, th.text_dim.c()), gap(4.0, 1.0), icon("expand_more", 14.0, th.text_dim.c())]).align(Center))));
    }
    let tabs_row = Rectangle::new().width(w).height(tab_h + 1.0).child(Column::new(children![
        Row::new(tabs).align(amane::Align::Start).height(tab_h),
        Rectangle::new().width(w).height(1.0).fill(th.line.c()),
    ]));

    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(heading), Box::new(tabs_row), Box::new(gap(1.0, 12.0))];
    let mut used_h = hh + tab_h + 1.0 + 12.0;
    if !v.status.is_empty() && v.status != t("подключаюсь…") {
        col.push(Box::new(Rectangle::new().width(w).height(20.0).child(label(v.status.clone(), 12.0, th.danger.c()).elide())));
        used_h += 20.0;
    }

    // таблица и карточка сбоку (в узком окне карточки нет — щелчок сразу выбирает сервер) / the table and the side card (a narrow
    // window has no card: a click picks the server right away)
    let table_w = w;
    let area_h = (h - used_h).max(120.0);
    let detail = DETAIL.with(|d| d.borrow().clone())
        .filter(|(dg, di)| groups.iter().any(|g| s(g, "id") == dg && g.get("nodes").and_then(Value::as_array).is_some_and(|a| *di < a.len())))
        .or_else(|| (sel_i >= 0).then(|| (sel_gid.clone(), sel_i as usize)));
    let renaming = vpnui::renaming();

    let table: Rectangle = if g.is_none() || nodes.is_empty() {
        let text = if g.is_none() { t("серверов нет — «добавить» → из буфера или из файла") }
                   else if g.as_ref().is_some_and(|g| s(g, "type") == "sub") { t("подписка пока пустая — «⋮» → «обновить подписку»") }
                   else { t("в группе пусто") };
        Rectangle::new().width(table_w).height(area_h).radius(sz.tile_r()).fill(th.surface.c()).align_child(Center, Center)
            .child(label(text, 13.0, th.text_dim.c()))
    } else {
        // серверы — карточками, как в Exclave: имя крупно, ниже вид, шифрование и адрес, справа задержка (цветом) и трафик;
        // текущий — полоской акцента слева, открытый в карточке — тональной подсветкой (неко, 15.12)
        // the servers as cards, as in Exclave: the name big, the kind, security and address under it, the latency (in colour)
        // and traffic on the right; the current one has an accent bar on the left, the one open in the card a tonal highlight
        // (neko, 15 Dec)
        let wide = table_w >= 560.0;
        let rh = (c * 1.55).round();
        let order = vpn::order(g.as_ref().unwrap_or(&Value::Null));
        let n_rows = order.len();
        let in_draft = vpn::draft().is_some();
        // строятся только видимые строки (kit::virtual_list): подписка на сотни серверов не тормозит окно / only the visible rows
        // are built (kit::virtual_list): a subscription of hundreds of servers doesn't slow the window
        let row_at = |k: usize| -> Box<dyn Widget> {
            let i = order[k];
            let n = &nodes[i];
            let corners = parts::tile_corners(k, n_rows, sz.tile_r());
            if renaming == Some((gid.clone(), Some(i))) {
                return Box::new(parts::tile(Rectangle::new().width(table_w).height(rh).fill(th.surface.c()), corners)
                    .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 }).align_child(amane::Start, Center)
                    .child(vpnui::rename_row(th, hov, table_w - 16.0)));
            }
            let current = gid == sel_gid && sel_i == i as i64;
            let shown = detail.as_ref().is_some_and(|(dg, di)| *dg == gid && *di == i) && with_card;
            let unreachable = n.get("ping").and_then(Value::as_i64) == Some(-1);
            let id = crate::ui::id(format!("vpnw-n-{gid}-{i}"));
            let (fill, ink, dim) = if shown { (th.quiet(), th.on_quiet(), th.on_quiet()) }
                else if hov.is(id) { (th.card_hi.c(), th.text.c(), th.text_dim.c()) }
                else { (th.surface.c(), th.text.c(), th.text_dim.c()) };
            // значок: у текущего — на печеньке акцента, крутится, пока подключено / the icon: the current one's sits on an accent
            // cookie that turns while connected
            let d = (rh * 0.56).round();
            let pic: Box<dyn Widget> = if current {
                let spin = if v.running { crate::kit::spin(th) } else { 0.0 };
                Box::new(Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
                    Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
                        crate::shapes::path(crate::forms::of(crate::forms::Role::ManagerItem), d / 2.0, d / 2.0, d / 2.0, spin),
                        if v.running { th.accent.c() } else { th.text_dim.c() })) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(icon(vpnui::glyph(n), d * 0.46, th.on_accent.c()))),
                ])))
            } else {
                Box::new(Rectangle::new().width(d).height(d).radius(amane::Full).fill(th.tonal()).align_child(Center, Center)
                    .child(icon(vpnui::glyph(n), d * 0.44, dim)))
            };
            let mut facts = vec![proto_text(n)];
            let sec = security(n);
            if !sec.is_empty() {
                facts.push(sec.to_string());
            }
            if wide {
                facts.push(address(n));
            }
            let right_w = if wide { 150.0 } else { 84.0 };
            let tw = (table_w - 16.0 - 14.0 - d - 14.0 - right_w).max(80.0);
            let mut right: Vec<Box<dyn Widget>> = vec![Box::new(label(ping_text(n), 13.5, if shown { ink } else { ping_color(th, n) }).weight(amane::Weight::Bold))];
            if wide && traffic_text(n) != "—" {
                right.push(Box::new(label(traffic_text(n), 11.0, dim)));
            }
            let bar_w = crate::motion::morph_soft(crate::ui::id(format!("vpnw-cur-{gid}-{i}")), current).clamp(0.0, 1.0) * 4.0;
            let (g_a, g_b, g_c) = (gid.clone(), gid.clone(), gid.clone());
            let (dname, dglyph) = (s(n, "name").to_string(), vpnui::glyph(n));
            let carried = DRAG.with(|d| d.borrow().as_ref().is_some_and(|d| d.active.is_some() && d.gid == gid && d.i == i));
            let card = parts::tile(Rectangle::new().width(table_w).height(rh).fill(fill), corners).clip()
                .cursor(Pointer)
                .opacity(if carried { 0.3 } else if unreachable { 0.6 } else { 1.0 })
                .on_hover(move |inside| Hover::set(id, inside))
                .on_drag(move |p| drag_move(&g_c, i, &dname, dglyph, (table_w, rh), p))
                .on_release(drag_end)
                .on_click(move |b| match b {
                    _ if JUST_DRAGGED.with(|c| c.replace(false)) => {}
                    Button::Right => vpnui::node_menu_at(g_a.clone(), i),
                    _ if in_draft => vpn::draft_add(&g_b, i),
                    _ if with_card => {
                        set_detail(g_b.clone(), i);
                        vpn::forget_pick_hint();
                    }
                    _ => vpn::select(&g_b, i),
                })
                .child(amane::Stack::new(vec![
                    Box::new(Rectangle::new().width(bar_w.max(0.0)).height(rh).fill(th.accent.c())) as Box<dyn Widget>,
                    Box::new(Rectangle::new().width(table_w).height(rh).padding(Padding { top: 0.0, right: 16.0, bottom: 0.0, left: 14.0 })
                        .child(Row::new(children![
                            pic,
                            gap(14.0, 1.0),
                            Column::new(children![
                                sized(tw, 21.0, label(s(n, "name").to_string(), 14.5, ink).weight(if current { amane::Weight::Bold } else { crate::theme::base_weight() }).elide()),
                                sized(tw, 17.0, label(facts.join(" · "), 11.5, dim).elide()),
                            ]).gap(2.0),
                            gap(Parent, 1.0),
                            Column::new(right).gap(2.0).align(amane::Align::End).width(right_w),
                        ]).height(rh).align(Center))),
                ]));
            Box::new(card)
        };
        Rectangle::new().width(table_w).height(area_h)
            .child(crate::kit::virtual_list("vpnw-table", n_rows, rh, parts::TILE_GAP, table_w, area_h, row_at))
    };

    col.push(Box::new(table));
    Rectangle::new().width(w).height(h).child(Column::new(col).width(Parent))
}

// карточка сервера: фигура со значком, имя крупно, сведения строками и действия / the server's card: a shape with the icon, the
// name big, the facts as lines and the actions
#[allow(clippy::too_many_arguments)]
fn server_card(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, node: Option<(String, usize, Value)>, groups: &[Value],
               sel_gid: &str, sel_i: i64, running: bool) -> Rectangle {
    let base = Rectangle::new().width(w).height(h).radius(sz.tile_r()).fill(th.surface.c());
    let Some((gid, i, n)) = node else {
        return base.align_child(Center, Center).child(label(t("выбери сервер в таблице"), 14.0, th.text_dim.c()));
    };
    // текст крупнее (неко: «свободного места там много, а текст плохо читается») / bigger text (neko: "there's plenty of room
    // and the text reads poorly")
    let pad = 22.0;
    let inner = w - 2.0 * pad;
    let current = gid == sel_gid && sel_i == i as i64;
    let live = current && running;
    let d = 76.0;
    let pic = Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
        Box::new(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(
            crate::shapes::path(crate::forms::of(crate::forms::Role::ManagerHero), d / 2.0, d / 2.0, d / 2.0, if live { crate::kit::spin(th) } else { 0.0 }),
            if live { th.accent.c() } else { th.surface_hi.c() })) as Box<dyn amane::Shape>])) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center)
            .child(icon(vpnui::glyph(&n), 30.0, if live { th.on_accent.c() } else { th.text.c() }))),
    ]));
    let group_name = groups.iter().find(|g| s(g, "id") == gid).map(|g| s(g, "name").to_string()).unwrap_or_default();
    let mut col: Vec<Box<dyn Widget>> = vec![
        Box::new(pic),
        Box::new(gap(1.0, 14.0)),
        Box::new(crate::ui::para_b(s(&n, "name").to_string(), 24.0, th.text.c(), inner, 2)),
        Box::new(gap(1.0, 4.0)),
        Box::new(label(if live { t("подключено").to_string() } else if current { t("выбран, VPN выключен").to_string() } else { group_name.clone() }, 15.0, th.text_dim.c())),
        Box::new(gap(1.0, 18.0)),
    ];
    let transport = n.pointer("/outbound/transport/type").and_then(Value::as_str).unwrap_or("").to_string();
    let tls = if n.pointer("/outbound/tls/reality/enabled").and_then(Value::as_bool) == Some(true) { "Reality" }
              else if n.pointer("/outbound/tls/enabled").and_then(Value::as_bool) == Some(true) { "TLS" } else { "" };
    let mut facts: Vec<(&str, String)> = vec![(t("тип"), proto_text(&n)), (t("адрес"), address(&n))];
    if !transport.is_empty() { facts.push((t("транспорт"), transport)); }
    if !tls.is_empty() { facts.push((t("шифрование"), tls.to_string())); }
    facts.push((t("задержка"), ping_text(&n)));
    facts.push((t("трафик"), traffic_text(&n)));
    facts.push((t("группа"), group_name));
    for (k, val) in facts {
        col.push(Box::new(Rectangle::new().width(inner).height(34.0).child(Row::new(children![
            Rectangle::new().width(inner * 0.38).height(34.0).align_child(amane::Start, Center).child(label(k.to_string(), 14.5, th.text_dim.c())),
            Rectangle::new().width(inner * 0.62).height(34.0).align_child(amane::End, Center).child(label(val, 15.0, th.text.c()).elide()),
        ]).align(Center))));
    }
    col.push(Box::new(gap(1.0, 20.0)));
    // действия: главное — подключиться (или выключить, если он и работает) / the actions: the main one is connect (or switch
    // off, if it's the one running)
    let (g1, g2, g3, g4, cur) = (gid.clone(), gid.clone(), gid.clone(), gid.clone(), s(&n, "name").to_string());
    let c = (sz.ctl() * 1.15).round();
    let main_id = "vpnw-card-go";
    let (main_txt, main_ic) = if live { (t("отключить"), "close") } else { (t("подключиться"), "vpn") };
    col.push(Box::new(crate::motion::pressable(Rectangle::new().width(inner).height(c).radius(c / 2.0)
        .fill(if hov.is(main_id) { crate::theme::tone_of(th.accent, 0.85, 0.5) } else { th.accent.c() }).cursor(Pointer)
        .on_hover(move |inside| Hover::set(main_id, inside))
        .on_click(move |_| if live { vpn::disconnect() } else { vpn::select(&g1, i); vpn::connect() })
        .align_child(Center, Center)
        .child(Row::new(children![icon(main_ic, c * 0.34, th.on_accent.c()), gap(8.0, 1.0), label(main_txt.to_string(), 15.0, th.on_accent.c()).weight(amane::Weight::Bold)]).align(Center)), main_id)));
    col.push(Box::new(gap(1.0, 8.0)));
    let half = (inner - 8.0) / 2.0;
    let small = |id: &'static str, glyph: &'static str, text: &str, danger: bool, f: Box<dyn Fn()>| -> Box<dyn Widget> {
        let ink = if danger { th.danger.c() } else { th.text.c() };
        Box::new(crate::motion::pressable(Rectangle::new().width(half).height(c).radius(c / 2.0)
            .fill(if hov.is(id) { th.tonal_hi() } else { th.frame_hi.c() }).cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| f())
            .align_child(Center, Center)
            .child(Row::new(children![icon(glyph, c * 0.3, ink), gap(6.0, 1.0), label(text.to_string(), 14.0, ink)]).align(Center)), id))
    };
    col.push(Box::new(Row::new(vec![
        small("vpnw-card-ren", "edit", t("переименовать"), false, Box::new(move || vpnui::rename_start(g2.clone(), Some(i), &cur))),
        small("vpnw-card-del", "bin", t("удалить"), true, Box::new(move || vpn::remove_node(&g3, i))),
    ]).gap(8.0)));
    col.push(Box::new(gap(1.0, 8.0)));
    col.push(Box::new(Row::new(vec![
        small("vpnw-card-ping", "public", t("задержка"), false, Box::new(move || vpn::ping(&g4))),
        small("vpnw-card-chain", "arrow_right", t("в цепочку"), false, Box::new({ let g = gid.clone(); move || { vpn::draft_start(); vpn::draft_add(&g, i) } })),
    ]).gap(8.0)));
    base.padding(pad).child(ScrollArea::new("vpnw-card", Column::new(col).width(Parent)).width(Parent).height(h - 2.0 * pad))
}

// ── журнал ядра: последние строки, свежие снизу; «копировать» — весь / the core log: the last lines, fresh at the bottom;
//    "copy" takes it all ──
fn log_page(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32) -> Rectangle {
    let log = vpn::log_text();
    let (copy, cw) = parts::tonal_btn(th, hov, sz, "vpnw-log-copy", "copy", t("копировать"), || crate::objects::copy(vpn::log_text()));
    let right = Rectangle::new().width(cw).height(sz.ctl()).child(Row::new(vec![Box::new(copy) as Box<dyn Widget>]));
    let (heading, hh) = parts::page_heading(th, sz, w, Tab::Log.title(), Tab::Log.sub(), Some(Box::new(right)));
    let lines: Vec<&str> = log.lines().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
    let area_h = (h - hh - 8.0).max(80.0);
    let body: Box<dyn Widget> = if lines.is_empty() {
        Box::new(Rectangle::new().width(w).height(area_h).radius(sz.tile_r()).fill(th.surface.c()).align_child(Center, Center)
            .child(label(t("пока пусто — ядро ещё ничего не сказало"), 13.0, th.text_dim.c())))
    } else {
        let rows: Vec<Box<dyn Widget>> = lines.iter().map(|l| {
            let bad = l.contains("ERROR") || l.contains("FATAL") || l.contains("error");
            Box::new(Rectangle::new().width(Parent).height(19.0).align_child(amane::Start, Center)
                .child(label(l.to_string(), 11.5, if bad { th.danger.c() } else { th.text_dim.c() }).elide())) as Box<dyn Widget>
        }).collect();
        Box::new(Rectangle::new().width(w).height(area_h).radius(sz.tile_r()).fill(th.surface.c()).padding(14.0)
            .child(ScrollArea::new("vpnw-log", Column::new(rows).width(Parent)).width(Parent).height(area_h - 28.0)))
    };
    Rectangle::new().width(w).height(h).child(Column::new(children![heading, gap(1.0, 8.0), body]).width(Parent))
}

// настройки группы на месте карточки сервера: шапка с названием и «закрыть», строки настроек, внизу — частые действия
// the group's settings in place of the server card: a header with the name and "close", the settings rows, the common
// actions at the bottom
fn group_panel(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32, gid: &str) -> Rectangle {
    let g = vpn::groups(&Vpn::read().st).into_iter().find(|g| s(g, "id") == gid);
    let Some(g) = g else { return Rectangle::new().width(w).height(h) };
    let pad = 18.0;
    let inner = w - 2.0 * pad;
    let c = sz.ctl();
    let is_sub = s(&g, "type") == "sub";
    let close = crate::kit::icon_btn(th, hov, "vpnw-gp-close", "close", false, || edit_group(None));
    let head = Row::new(children![
        Column::new(children![
            sized(inner - 44.0, 28.0, crate::ui::heading(s(&g, "name"), 20.0, th.text.c())),
            label(if is_sub { t("подписка") } else { t("своя группа") }, 12.0, th.text_dim.c()),
        ]).gap(2.0),
        gap(Parent, 1.0),
        close,
    ]).width(inner).align(Center);
    let (g1, g2) = (gid.to_string(), gid.to_string());
    let mut acts: Vec<Box<dyn Widget>> = Vec::new();
    if is_sub {
        let (b, _) = parts::tonal_btn(th, hov, sz, "vpnw-gp-upd", "refresh", t("обновить"), move || vpn::update_sub(&g1));
        acts.push(Box::new(b));
    }
    let (b, _) = parts::tonal_btn(th, hov, sz, "vpnw-gp-ping", "public", t("задержка"), move || vpn::ping(&g2));
    acts.push(Box::new(b));
    let acts_h = c;
    let rows_h = h - 2.0 * pad - 50.0 - 14.0 - acts_h - 14.0;
    let mut list = crate::settings::vpn_group(th, hov, sz, inner - 14.0, gid);
    list.push(Box::new(gap(1.0, 12.0)));
    Rectangle::new().width(w).height(h).radius(sz.tile_r()).fill(th.surface.c()).padding(pad)
        .child(Column::new(children![
            Rectangle::new().width(inner).height(50.0).child(head),
            gap(1.0, 14.0),
            ScrollArea::new("vpnw-gp", Column::new(list).width(Parent)).width(inner).height(rows_h.max(60.0)),
            gap(1.0, 14.0),
            Row::new(acts).gap(8.0).height(acts_h).align(Center),
        ]))
}

// быстрый журнал: последние строки ядра, свежие внизу; «весь журнал» — на страницу / the quick log: the core's last lines,
// newest at the bottom; "whole log" goes to the page
fn quick_log(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32) -> Rectangle {
    let log = vpn::log_text();
    let line_h = 18.0;
    let head_h = 34.0;
    let fit = (((h - head_h - 20.0) / line_h).floor().max(1.0)) as usize;
    let lines: Vec<&str> = log.lines().rev().take(fit).collect::<Vec<_>>().into_iter().rev().collect();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    if lines.is_empty() {
        rows.push(Box::new(label(t("пока пусто — ядро ещё ничего не сказало"), 12.0, th.text_dim.c())));
    }
    for l in lines {
        let bad = l.contains("ERROR") || l.contains("FATAL") || l.contains("error");
        let warn = l.contains("WARN");
        rows.push(Box::new(Rectangle::new().width(w - 32.0).height(line_h).align_child(amane::Start, Center)
            .child(amane::Text::new(l.to_string()).font(crate::theme::MONO_FONT).size(crate::ui::fs(11.0))
                .color(if bad { th.danger.c() } else if warn { th.text.c() } else { th.text_dim.c() }).elide())));
    }
    let (all, _) = parts::tonal_btn(th, hov, sz, "vpnw-ql-all", "list", t("весь журнал"), || {
        QUICK_LOG.with(|c| c.set(false));
        set_tab(TABS.iter().position(|t| *t == Tab::Log).unwrap_or(0));
    });
    let close = crate::kit::icon_btn(th, hov, "vpnw-ql-close", "close", false, toggle_quick_log);
    Rectangle::new().width(w).height(h).radius(sz.tile_r()).fill(th.frame_hi.c()).border(1.0, th.line.c()).padding(16.0)
        .child(Column::new(children![
            Row::new(children![
                label(t("журнал"), 13.0, th.text.c()).weight(amane::Weight::Bold),
                gap(Parent, 1.0),
                all,
                gap(6.0, 1.0),
                close,
            ]).width(Parent).height(head_h - 6.0).align(Center),
            gap(1.0, 6.0),
            Column::new(rows).width(Parent),
        ]))
}

// ── строка состояния: что происходит, куда подключено, скорость; справа — «пуск/стоп» ──
// ── the status bar: what's happening, where it's connected, the speed; "play/stop" on the right ──
fn status_bar(th: &Theme, hov: &Hover, sz: Sz, w: f32, h: f32) -> Rectangle {
    let v = Vpn::read();
    let connecting = v.st.get("wanted").and_then(Value::as_bool).unwrap_or(false) && v.status == t("подключаюсь…");
    let on = v.running || connecting;
    let name = vpn::selected(&v.st).map(|n| s(&n, "name").to_string()).unwrap_or_default();
    let state = if v.running { t("подключено") } else if connecting { t("подключаюсь…") } else if !v.has_core { t("нет sing-box") } else { t("выключен") };
    let port = v.st.get("port").and_then(Value::as_u64).unwrap_or(2080);
    let mode = if vpn::flag(&v.st, "tun") { t("весь трафик") } else { t("только прокси") };
    let sub = [name, mode.to_string(), format!(":{port}")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
    let pad = 16.0;
    let d = (h - 16.0).round();
    let mut right: Vec<Box<dyn Widget>> = Vec::new();
    if v.running {
        let live = match v.live { 0 => String::new(), x if x < 0 => t("не отвечает").to_string(), x => format!("{x} {}", t("мс")) };
        let stat = |ic: &'static str, text: String| -> Box<dyn Widget> {
            Box::new(Row::new(children![icon(ic, 12.0, th.text_dim.c()), gap(4.0, 1.0), label(text, 13.0, th.text.c()).weight(amane::Weight::Bold)]).align(Center))
        };
        right.push(stat("arrow_up", crate::net::rate(v.up as f64)));
        right.push(Box::new(gap(14.0, 1.0)));
        right.push(stat("arrow_down", crate::net::rate(v.down as f64)));
        if !live.is_empty() {
            right.push(Box::new(gap(14.0, 1.0)));
            right.push(stat("public", live));
        }
        right.push(Box::new(gap(18.0, 1.0)));
    }
    // кнопка быстрого журнала / the quick log button
    let ql = QUICK_LOG.with(Cell::get);
    let qd = (d * 0.78).round();
    right.push(Box::new(Rectangle::new().width(qd).height(qd).radius(amane::Full)
        .fill(if ql { th.quiet() } else if hov.is("vpnw-ql") { th.tonal_hi() } else { th.tonal() }).cursor(Pointer)
        .on_hover(|inside| Hover::set("vpnw-ql", inside))
        .on_click(|_| toggle_quick_log())
        .align_child(Center, Center).child(icon("code", (qd * 0.42).round(), if ql { th.on_quiet() } else { th.text.c() }))));
    right.push(Box::new(gap(10.0, 1.0)));
    // «пуск/стоп» — та же фигура, что у мини-менеджера, в скруглённом квадрате семьи / "play/stop": the same shape as the
    // mini-manager's, in the family's rounded square
    let k = vpnui::play_stop_t(on);
    let hot = hov.is("vpnw-go");
    let face = if hot { parts::mix_color(th.text.a(0.16), crate::theme::tone_of(th.accent, 0.85, 0.5), k) } else { parts::mix_color(th.surface_hi.c(), th.accent.c(), k) };
    let ink = if k < 0.5 { th.text.c() } else { th.on_accent.c() };
    right.push(Box::new(Rectangle::new().width(d).height(d).radius(d / 2.0).fill(face).cursor(Pointer)
        .on_hover(|inside| Hover::set("vpnw-go", inside))
        .on_click(|_| vpn::toggle())
        .child(amane::Canvas::new().width(d).height(d).shapes(vec![Box::new(amane::Shape::fill(vpnui::play_stop(d, k), ink)) as Box<dyn amane::Shape>]))));
    let dot = Rectangle::new().width(10.0).height(10.0).radius(amane::Round)
        .fill(if v.running { th.accent.c() } else if connecting { th.text.c() } else { th.text_dim.a(0.6) });
    Rectangle::new().width(w).height(h).radius(sz.tile_r()).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: pad })
        .child(Row::new(children![
            dot,
            gap(12.0, 1.0),
            Column::new(children![
                label(state.to_string(), 14.0, th.text.c()).weight(amane::Weight::Bold),
                label(sub, 11.5, th.text_dim.c()).elide(),
            ]).gap(2.0),
            gap(Parent, 1.0),
            Row::new(right).align(Center),
        ]).width(Parent).height(h).align(Center))
}
