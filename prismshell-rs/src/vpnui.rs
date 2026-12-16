// окно и всплывашка VPN (ROADMAP → «VPN по образцу Exclave», шаг 2). Сверху — заголовок с переключателем и двумя кнопками,
// как в Exclave: «+» (файлик с плюсом) — из файла, из буфера, своя конфигурация, балансировщик, прокси-цепочка; «⋮» — для
// открытой группы: сбросить статистику трафика, дедупликация, тест подключения ▸, обновить подписку, сортировать ▸.
// Ниже — что сейчас подключено (щелчок — проверить задержку), группа и её серверы: щелчок — выбрать (при включённом VPN —
// сразу переключиться), ПКМ — меню сервера. Пока собирается цепочка, щелчок добавляет сервер в неё.
// the VPN window and popup (ROADMAP → "VPN after Exclave", step 2). On top, a heading with a switch and two buttons, as in
// Exclave: "+" (a file with a plus): from a file, from the clipboard, a custom configuration, a balancer, a proxy chain; "⋮"
// for the open group: reset traffic stats, dedup, connection test ▸, update the subscription, sort ▸.
// Below: what's connected now (a click checks the latency), the group and its servers: a click picks one (with the VPN on
// it switches right away), a right click opens the server's menu. While a chain is being assembled, a click adds to it.

use std::sync::Mutex;

use amane::{Button, Column, Padding, Rectangle, Row, Service, TextInput, Widget, children};
use serde_json::Value;

use crate::kit::{Line, Page, card, empty_card, icon_btn, page_head, section, text_btn};
use crate::l10n::t;
use crate::menu::{self, Item, item, sep, sub};
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::label;
use crate::vpn::{self, Vpn};

// какая группа открыта — одна на окно и всплывашку; общая между потоками: выбор файла заканчивается в фоновом потоке
// which group is open: one for the window and the popup; shared between threads: picking a file finishes in a background thread
static VIEW: Mutex<String> = Mutex::new(String::new());

// что сейчас переименовывается: сервер (группа, номер) или группа (номер — None) / what's being renamed right now: a server
// (group, index) or a group (index None)
static RENAME: Mutex<Option<(String, Option<usize>)>> = Mutex::new(None);
const RENAME_ID: &str = "vpn-rename";

// открытая группа и что сейчас переименовывается — для окна VPN (vpnwin.rs) / the open group and what's being renamed, for the
// VPN window (vpnwin.rs)
pub(crate) fn view_group() -> String {
    VIEW.lock().map(|x| x.clone()).unwrap_or_default()
}

pub(crate) fn renaming() -> Option<(String, Option<usize>)> {
    RENAME.lock().ok().and_then(|r| r.clone())
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn set_view(gid: String) {
    *VIEW.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = gid;
    crate::theme::touch();
}

pub(crate) fn rename_start(gid: String, i: Option<usize>, cur: &str) {
    TextInput::set_text(RENAME_ID, cur);
    crate::qs::focus_once(RENAME_ID);
    *RENAME.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some((gid, i));
    crate::theme::touch();
}

fn rename_done(save: bool) {
    let target = RENAME.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take();
    if let (true, Some((gid, i))) = (save, target) {
        let name = TextInput::text(RENAME_ID);
        match i {
            Some(i) => vpn::rename_node(&gid, i, &name),
            None => vpn::rename_group(&gid, &name),
        }
    }
    crate::theme::touch();
}

// поле переименования на месте строки: Enter или галочка — сохранить, крестик — отмена
// the rename field in place of the row: Enter or the check saves, the cross cancels
pub(crate) fn rename_row(th: &Theme, hov: &Hover, w: f32) -> Row {
    let input = Rectangle::new().width(w - 2.0 * 34.0 - 12.0).height(34.0).radius(12.0).fill(th.surface_hi.c())
        .border(1.0, th.accent.c())
        .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, amane::Center)
        .child(crate::qs::focus_if(TextInput::new(RENAME_ID), RENAME_ID).size(crate::ui::fs(12.0)).color(th.text.c())
            .on_submit(|_| rename_done(true)));
    Row::new(children![
        input,
        icon_btn(th, hov, "vpn-rename-ok", "check", true, || rename_done(true)),
        icon_btn(th, hov, "vpn-rename-no", "close", false, || rename_done(false)),
    ]).gap(6.0).height(34.0)
}

// байты по 1024, как у подписок и клиентов (100 ГБ тарифа — это 100 × 1024³) / bytes in 1024s, as subscriptions and clients
// count them (a 100 GB plan is 100 × 1024³)
pub(crate) fn bytes(b: u64) -> String {
    let f = b as f64;
    let (g, m, k) = (1024.0 * 1024.0 * 1024.0, 1024.0 * 1024.0, 1024.0);
    if f >= g { format!("{:.1} {}", f / g, t("ГБ")) } else if f >= m { format!("{:.0} {}", f / m, t("МБ")) } else { format!("{:.0} {}", f / k, t("КБ")) }
}

pub(crate) fn glyph(n: &Value) -> &'static str {
    match s(n, "proto") {
        "chain" => "arrow_right",
        "balancer" => "sliders",
        "custom" => "code",
        _ => "public",
    }
}

fn anchor() -> menu::Anchor {
    crate::barpop::pointer_anchor()
}

// «+» / "+"
pub(crate) fn add_menu(view: String) {
    let (v1, v2, v3, v4, v5) = (view.clone(), view.clone(), view.clone(), view.clone(), view);
    menu::open(vec![
        item("file", t("из файла"), move || vpn::import_file(v1.clone(), set_view)),
        item("clipboard", t("из буфера обмена"), move || { if let Some(g) = vpn::import_clipboard(&v2) { set_view(g) } }),
        sep(),
        item("code", t("своя конфигурация"), move || { if let Some(g) = vpn::add_custom(&v3) { set_view(g) } }),
        item("sliders", t("балансировщик"), move || { if let Some(g) = vpn::add_balancer(&v4) { set_view(g) } }),
        item("arrow_right", t("прокси-цепочка"), move || { let _ = &v5; vpn::draft_start() }),
    ], anchor());
}

// «⋮» для открытой группы / "⋮" for the open group
pub(crate) fn more_menu(g: &Value) {
    menu::open(more_items(g), anchor());
}

pub(crate) fn more_items(g: &Value) -> Vec<Item> {
    let gid = s(g, "id").to_string();
    let sort = s(g, "sort").to_string();
    let is_sub = s(g, "type") == "sub" && !s(g, "url").is_empty();
    let c = |f: fn(&str)| { let gid = gid.clone(); move || f(&gid) };
    let srt = |mode: &'static str| { let gid = gid.clone(); move || vpn::set_sort(&gid, mode) };
    let mut items: Vec<Item> = vec![
        item("refresh", t("сбросить статистику трафика"), c(vpn::reset_traffic)),
        item("copy", t("дедупликация"), c(vpn::dedup)),
        sub("public", t("тест подключения"), vec![
            item("public", "URL test", c(vpn::ping)),
            item("close", t("сбросить результаты теста"), c(vpn::reset_tests)),
            item("bin", t("удалить недоступные"), c(vpn::remove_unavailable)).danger(),
        ]),
    ];
    if is_sub {
        items.push(item("refresh", t("обновить подписку"), c(vpn::update_sub)));
    }
    items.push(sub("list", t("сортировать"), vec![
        item("list", t("по происхождению"), srt("")).checked(sort.is_empty()),
        item("description", t("по имени"), srt("name")).checked(sort == "name"),
        item("bolt", t("по задержке"), srt("ping")).checked(sort == "ping"),
    ]));
    // переименовать и удалить — тоже здесь: «⋮» у открытой группы — все её действия / rename and delete live here too: the open
    // group's "⋮" holds all its actions
    let (id1, id2, name) = (gid.clone(), gid.clone(), s(g, "name").to_string());
    items.push(sep());
    items.push(item("edit", t("переименовать группу"), move || rename_start(id1.clone(), None, &name)));
    items.push(item("bin", format!("{} «{}»", t("удалить группу"), s(g, "name")), move || vpn::remove_group(&id2)).danger());
    items
}

// стратегии балансировщика и их имена / balancer strategies and their names
const STRATEGIES: [(&str, &str); 4] = [
    ("leastPing", "наименьший пинг"), ("leastLoad", "наименьшая нагрузка"), ("random", "случайный сервер"), ("roundRobin", "по кругу"),
];

fn strategy_name(key: &str) -> &'static str {
    STRATEGIES.iter().find(|(k, _)| *k == key).map(|(_, l)| *l).unwrap_or("наименьший пинг")
}

// меню сервера; у балансировщика — ещё «серверы из группы ▸» и «проверять ▸» / a server's menu; a balancer also gets
// "servers from group ▸" and "check every ▸"
// по номеру: сервер и группы читаются в момент щелчка, а не копируются в каждую строку при отрисовке (с подпиской на сотни
// серверов копии всех групп в каждой строке и были тормозом при открытии) / by index: the server and the groups are read at click
// time instead of being copied into every row while drawing (with a subscription of hundreds of servers, copies of all groups in
// every row were the lag on opening)
pub(crate) fn node_menu_at(gid: String, i: usize) {
    let (n, groups) = {
        let v = Vpn::read();
        let groups = vpn::groups(&v.st);
        let n = groups.iter().find(|g| s(g, "id") == gid).and_then(|g| g.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(i)).cloned();
        (n, groups)
    };
    if let Some(n) = n {
        node_menu(gid, i, &n, &groups);
    }
}

pub(crate) fn node_menu(gid: String, i: usize, n: &Value, groups: &[Value]) {
    let (g1, g2, g3, g4) = (gid.clone(), gid.clone(), gid.clone(), gid.clone());
    let cur = s(n, "name").to_string();
    let mut items = vec![
        crate::menu::header(cur.clone(), String::new()),
        item("vpn", t("подключиться"), move || { vpn::select(&g1, i); vpn::connect() }),
        item("edit", t("переименовать"), move || rename_start(g4.clone(), Some(i), &cur)),
    ];
    if s(n, "proto") == "balancer" {
        let cur = s(n, "group").to_string();
        let members: Vec<Item> = groups.iter().map(|g| {
            let (gid, over) = (gid.clone(), s(g, "id").to_string());
            item("vpn", s(g, "name").to_string(), move || vpn::set_balancer(&gid, i, Some(over.clone()), None)).checked(s(g, "id") == cur)
        }).collect();
        items.push(sub("folder", t("серверы из группы"), members));
        let iv = n.get("interval").and_then(Value::as_u64).unwrap_or(180);
        let every: Vec<Item> = [(60u64, t("раз в минуту")), (180, t("раз в 3 минуты")), (600, t("раз в 10 минут"))].into_iter().map(|(sec, label)| {
            let gid = gid.clone();
            item("clock", label, move || vpn::set_balancer(&gid, i, None, Some(sec))).checked(iv == sec)
        }).collect();
        items.push(sub("history", t("проверять задержку"), every));
        // стратегия: «наименьший пинг» умеет sing-box, остальные — Xray (vpncfg.rs) / the strategy: sing-box does "least ping",
        // Xray the rest (vpncfg.rs)
        let st_cur = { let x = s(n, "strategy"); if x.is_empty() { "leastPing" } else { x } }.to_string();
        let strategies: Vec<Item> = STRATEGIES.iter().map(|(key, label)| {
            let gid = gid.clone();
            let it = item("sliders", t(label), move || vpn::set_balancer_strategy(&gid, i, key)).checked(st_cur == *key);
            if *key == "leastPing" { it } else { it.hint("Xray") }
        }).collect();
        items.push(sub("sliders", t("стратегия"), strategies));
    } else {
        items.push(item("arrow_right", t("начать цепочку с него"), move || { vpn::draft_start(); vpn::draft_add(&g2, i) }));
    }
    items.push(sep());
    items.push(item("bin", t("удалить"), move || vpn::remove_node(&g3, i)).danger());
    menu::open(items, anchor());
}

// группы: переключиться; для открытой — переименовать, обновить (подписку), удалить. Новая подписка — ссылкой из буфера
// через «+» → «из буфера обмена»
// groups: switch; for the open one: rename, update (a subscription), remove. A new subscription is a link from the clipboard
// via "+" → "from the clipboard"
fn group_menu(groups: &[Value], cur: &str) {
    let mut items: Vec<Item> = groups.iter().map(|g| {
        let id = s(g, "id").to_string();
        let n = g.get("nodes").and_then(Value::as_array).map(Vec::len).unwrap_or(0);
        item(if s(g, "type") == "sub" { "refresh" } else { "folder" }, format!("{} · {n}", s(g, "name")), move || set_view(id.clone())).checked(s(g, "id") == cur)
    }).collect();
    if let Some(g) = groups.iter().find(|g| s(g, "id") == cur) {
        let (id1, id2, name) = (cur.to_string(), cur.to_string(), s(g, "name").to_string());
        items.push(sep());
        items.push(item("edit", t("переименовать группу"), move || rename_start(id1.clone(), None, &name)));
        items.push(item("bin", format!("{} «{}»", t("удалить группу"), s(g, "name")), move || vpn::remove_group(&id2)).danger());
    }
    menu::open(items, anchor());
}

pub fn page(th: &Theme, w: f32) -> Page {
    let hov = Hover::read();
    let v = Vpn::read();
    let inner = w - 2.0 * crate::kit::DPAD;
    let mut pg = Page::new();
    let groups = vpn::groups(&v.st);
    let sel_gid = s(&v.st, "selGroup").to_string();
    let sel_i = v.st.get("selNode").and_then(Value::as_i64).unwrap_or(-1);
    // открытая группа: своя, иначе выбранная, иначе первая / the open group: our own, else the chosen one, else the first
    let view = VIEW.lock().map(|x| x.clone()).unwrap_or_default();
    let g = groups.iter().find(|g| s(g, "id") == view)
        .or_else(|| groups.iter().find(|g| s(g, "id") == sel_gid))
        .or_else(|| groups.first()).cloned();
    let gid = g.as_ref().map(|g| s(g, "id").to_string()).unwrap_or_default();
    let draft = vpn::draft();

    // ── по макету неко (13.11): заголовок — окно, настройки, переключатель; карточка подключения; лента групп; серверы;
    //    кнопка запуска — плавающая в углу ──
    // ── after neko's mock-up (13 Nov): the heading has the window, settings and the switch; the connection card; a strip of
    //    groups; the servers; the launch button floats in the corner ──
    let connecting = v.st.get("wanted").and_then(Value::as_bool).unwrap_or(false) && v.status == t("подключаюсь…");
    let on = v.running || connecting;
    let sub_text = if v.running { t("подключено").to_string() } else if connecting { t("подключаюсь…").to_string() }
                   else if !v.has_core { t("нет sing-box").to_string() } else { t("выключен").to_string() };
    let mut btns: Vec<Box<dyn Widget>> = Vec::new();
    if let Some(b) = crate::apps::popup_app().map(|app| Box::new(icon_btn(th, &hov, "page-window", "open_in_full", false, move || crate::apps::open(app))) as Box<dyn Widget>) {
        btns.push(b);
    }
    // подключение, маршруты и DNS — в Настройках → VPN / the connection, routes and DNS: in Settings → VPN
    btns.push(Box::new(icon_btn(th, &hov, "vpn-settings", "settings", false, || crate::settings::open(Some(crate::settings::Section::Vpn)))));
    // тумблера нет: неко взял для макета заготовку от сети и «забыл убрать» — запуск только плавающей кнопкой
    // no toggle: neko built the mock-up on the network's and "forgot to remove it", launching is the floating button only
    pg.add(page_head(th, "VPN", &sub_text, btns, None), 32.0);

    // ── карточка подключения: сервер крупно, внизу жирно скорость и пинг; выключен — тихая плашка ──
    // ── the connection card: the server big, the speed and ping bold at the bottom; off: a quiet plate ──
    if let Some(n) = vpn::selected(&v.st) {
        let live = match v.live { 0 => String::new(), x if x < 0 => t("не отвечает").to_string(), x => format!("{x} {}", t("мс")) };
        let line = if v.running {
            [format!("↑ {}  ↓ {}", crate::net::rate(v.up as f64), crate::net::rate(v.down as f64)), live].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" • ")
        } else if connecting {
            t("подключаюсь…").to_string()
        } else if !v.has_core {
            t("нет sing-box — VPN не запустится").to_string()
        } else {
            t("выключен").to_string()
        };
        let (c, h) = crate::kit::hero_ex(th, &hov, "vpn-now", glyph(&n), s(&n, "name").to_string(), line, None, inner, true, !v.running,
            |_| if Vpn::read().running { vpn::test_current() });
        pg.add(c, h);
    }

    // ── кнопка запуска — плавающая, как на макете: круг, внутри треугольник M3 «пуск»; работает — квадратик «стоп» ──
    // ── the launch button floats, as in the mock-up: a circle with the M3 triangle "play" inside; running: a "stop" square ──
    {
        let d = 56.0;
        let hot = hov.is("vpn-fab");
        // выключен — серая, работает — акцент (базовый язык: активное акцентом, неактивное серым)
        // off: grey, running: the accent (the base language: active in the accent, inactive in grey)
        // цвет перетекает вместе с фигурой / the colour flows along with the shape
        let k = play_stop_t(on);
        let mix = |a: amane::Color, b: amane::Color| {
            let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
            amane::Color::rgba(m(a.red(), b.red()), m(a.green(), b.green()), m(a.blue(), b.blue()), m(a.alpha(), b.alpha()))
        };
        let face = if hot { mix(th.text.a(0.16), crate::theme::tone_of(th.accent, 0.85, 0.5)) } else { mix(th.surface_hi.c(), th.accent.c()) };
        // фигура не смешивается, а перескакивает на середине — иначе на сером посередине перехода её не видно (в монохроме)
        // the shape's colour doesn't blend but switches halfway, or it vanishes on the mid grey (in monochrome)
        let ink = if k < 0.5 { th.text.c() } else { th.on_accent.c() };
        let shape: Box<dyn amane::Shape> = Box::new(amane::Shape::fill(play_stop(d, k), ink));
        pg.fab(Rectangle::new().width(d).height(d).radius(crate::parts::own(d / 2.0)).fill(face).cursor(amane::Pointer)
            .shadow(amane::Shadow::drop(amane::Color::rgba(0, 0, 0, 90)))
            .on_hover(|inside| Hover::set("vpn-fab", inside))
            .on_click(|_| vpn::toggle())
            .child(amane::Canvas::new().width(d).height(d).shapes(vec![shape])), d);
    }

    if !v.status.is_empty() && v.status != t("подключаюсь…") {
        pg.add(crate::ui::para(v.status.clone(), 11.0, th.danger.c(), inner, 3), 16.0);
    }

    // ── сборка цепочки / assembling a chain ──
    if let Some(d) = &draft {
        let names: Vec<String> = d.iter().filter_map(|(g, i)| groups.iter().find(|x| s(x, "id") == g)
            .and_then(|x| x.get("nodes")).and_then(Value::as_array).and_then(|a| a.get(*i)).map(|n| s(n, "name").to_string())).collect();
        let text = if names.is_empty() { t("нажимай серверы по порядку: первый — вход, последний — выход в интернет").to_string() } else { names.join(" → ") };
        let save_to = gid.clone();
        let th_h = crate::ui::para_h(&text, 11.0, inner - 24.0, 3);
        pg.add(Rectangle::new().width(inner).height(th_h + 20.0).radius(14.0).fill(th.surface.c())
            .padding(Padding { top: 10.0, right: 12.0, bottom: 10.0, left: 12.0 })
            .child(Column::new(children![crate::ui::para(text, 11.0, th.text.c(), inner - 24.0, 3)])), th_h + 20.0);
        pg.add(Row::new(children![
            text_btn(th, &hov, "vpn-chain-ok", "check", t("сохранить цепочку"), true, move || vpn::draft_save(&save_to)),
            text_btn(th, &hov, "vpn-chain-no", "", t("отмена"), false, vpn::draft_cancel),
        ]).gap(8.0).height(34.0), 34.0);
    }

    // ── группа и её серверы / the group and its servers ──
    let Some(g) = g else {
        pg.add(empty_card(th, inner, "vpn", crate::l10n::v("серверов нет — «+» → из буфера или из файла", "серверов нет. «+» → из буфера или из файла.")), 56.0);
        return pg;
    };
    let pinging = v.pinging == gid;
    let nodes: Vec<Value> = g.get("nodes").and_then(Value::as_array).cloned().unwrap_or_default();
    // ── лента групп: открытая — разделённой кнопкой M3E [имя | ⋮] (⋮ — действия с группой), остальные — тихими таблетками;
    //    что не влезло — чипом «+N» со списком; в конце «+» — импорт. Три точки неко «не смог красиво обыграть» — они стали
    //    хвостом кнопки открытой группы: действия ведь относятся именно к ней ──
    // ── the group strip: the open one as an M3E split button [name | ⋮] (⋮ is the group's actions), the rest as quiet pills;
    //    what doesn't fit goes into a "+N" chip with a list; "+" at the end is import. neko "couldn't play the three dots
    //    nicely", so they became the open group's button tail: the actions are about that group anyway ──
    let renaming = RENAME.lock().ok().and_then(|r| r.clone());
    if renaming == Some((gid.clone(), None)) {
        pg.add(rename_row(th, &hov, inner), 34.0);
    } else {
        let (hb, hs) = (34.0, 28.0);
        let seg_c = crate::theme::tone_of(th.accent, 0.40, 0.3);
        let hot_c = crate::theme::tone_of(th.accent, 0.55, 0.35);
        let mut row: Vec<Box<dyn Widget>> = Vec::new();
        let mut used = 0.0;
        // открытая группа: имя + хвост «⋮» / the open group: the name + a "⋮" tail
        {
            let name = s(&g, "name").to_string();
            let nw = (crate::ui::text_width(&name, 12.5) + 30.0).min(inner * 0.45);
            let tail = 34.0;
            let gg = g.clone();
            let face = |hot: bool| if hot { crate::theme::tone_of(th.accent, 0.85, 0.5) } else { th.accent.c() };
            let small: amane::Radius = crate::parts::own(6.0).into();
            let round: amane::Radius = crate::parts::own(hb / 2.0).into();
            row.push(Box::new(Rectangle::new().width(nw).height(hb).radius_top_left(round).radius_bottom_left(round)
                .radius_top_right(small).radius_bottom_right(small).fill(th.accent.c()).align_child(amane::Center, amane::Center)
                .child(crate::ui::para_cb(name, 12.5, th.on_accent.c(), nw - 20.0, 1))));
            row.push(Box::new(crate::ui::gap(3.0, 1.0)));
            row.push(Box::new(Rectangle::new().width(tail).height(hb).radius_top_left(small).radius_bottom_left(small)
                .radius_top_right(round).radius_bottom_right(round).fill(face(hov.is("vpn-more"))).cursor(amane::Pointer)
                .on_hover(|inside| Hover::set("vpn-more", inside))
                .on_click(move |_| more_menu(&gg))
                .align_child(amane::Center, amane::Center).child(crate::ui::icon("more_vert", 13.0, th.on_accent.c()))));
            used += nw + 3.0 + tail;
        }
        // «+» в конце и место под «+N» / "+" at the end and room for "+N"
        let plus = hb;
        let more_w = 44.0;
        let others: Vec<&Value> = groups.iter().filter(|x| s(x, "id") != gid).collect();
        let mut shown = 0;
        for (k, o) in others.iter().enumerate() {
            let name = s(o, "name").to_string();
            let w = (crate::ui::text_width(&name, 11.0) + 24.0).min(inner * 0.3);
            let left_after = others.len() - k - 1;
            let room = inner - used - 8.0 - plus - if left_after > 0 { more_w + 8.0 } else { 0.0 };
            if w + 8.0 > room {
                break;
            }
            let oid = s(o, "id").to_string();
            let id = crate::ui::id(format!("vpn-g-{oid}"));
            row.push(Box::new(crate::ui::gap(8.0, 1.0)));
            row.push(Box::new(Rectangle::new().width(w).height(hs).radius(crate::parts::own(hs / 2.0)).fill(if hov.is(id) { hot_c } else { seg_c })
                .cursor(amane::Pointer).on_hover(move |inside| Hover::set(id, inside)).on_click(move |_| set_view(oid.clone()))
                .align_child(amane::Center, amane::Center).child(crate::ui::para_cb(name, 11.0, th.text.c(), w - 14.0, 1))));
            used += 8.0 + w;
            shown += 1;
        }
        if shown < others.len() {
            let (gs, cur) = (groups.clone(), gid.clone());
            row.push(Box::new(crate::ui::gap(8.0, 1.0)));
            row.push(Box::new(Rectangle::new().width(more_w).height(hs).radius(crate::parts::own(hs / 2.0))
                .fill(if hov.is("vpn-groups") { hot_c } else { seg_c }).cursor(amane::Pointer)
                .on_hover(|inside| Hover::set("vpn-groups", inside)).on_click(move |_| group_menu(&gs, &cur))
                .align_child(amane::Center, amane::Center).child(label(format!("+{}", others.len() - shown), 11.0, th.text.c()).weight(amane::Weight::Bold))));
        }
        let view_add = gid.clone();
        row.push(Box::new(Rectangle::new().width(1.0).height(hb)));
        let fill_w = (inner - used - plus - 1.0 - if shown < others.len() { 8.0 + more_w } else { 0.0 }).max(0.0);
        row.push(Box::new(Rectangle::new().width(fill_w).height(hb)));
        row.push(Box::new(Rectangle::new().width(plus).height(plus).radius(crate::parts::own(plus / 2.0))
            .fill(if hov.is("vpn-add") { hot_c } else { seg_c }).cursor(amane::Pointer)
            .on_hover(|inside| Hover::set("vpn-add", inside)).on_click(move |_| add_menu(view_add.clone()))
            .align_child(amane::Center, amane::Center).child(crate::ui::icon("plus", 14.0, th.accent.c()))));
        pg.add(Row::new(row).width(inner).height(hb).align(amane::Center), hb);
    }
    let title = format!("{} · {}", t("серверы"), nodes.len());
    pg.add(section(th, &if pinging { format!("{title} · {}", t("проверяю…")) } else { title }, None), 22.0);
    // трафик и срок подписки (из её заголовка) — тихой строкой / the subscription's traffic and expiry (from its header), as
    // a quiet line
    if let Some(info) = g.get("info").filter(|i| i.is_object()) {
        let num = |k: &str| info.get(k).and_then(Value::as_u64).unwrap_or(0);
        let used = num("upload") + num("download");
        let mut parts: Vec<String> = Vec::new();
        if num("total") > 0 {
            parts.push(format!("{} {} {}", bytes(used), t("из"), bytes(num("total"))));
        } else if used > 0 {
            parts.push(format!("{} {}", bytes(used), t("использовано")));
        }
        if num("expire") > 0 {
            if let Some(d) = chrono::DateTime::from_timestamp(num("expire") as i64, 0) {
                parts.push(format!("{} {}", t("до"), d.with_timezone(&chrono::Local).format("%d.%m.%Y")));
            }
        }
        if !parts.is_empty() {
            pg.add(label(parts.join(" · "), 10.0, th.text_dim.c()), 16.0);
        }
    }
    if nodes.is_empty() {
        // пустая подписка — скорее всего, ещё не обновилась / an empty subscription most likely hasn't updated yet
        let text = if s(&g, "type") == "sub" { t("подписка пока пустая — «⋮» → «обновить подписку»") } else { t("в группе пусто") };
        pg.add(empty_card(th, inner, "vpn", text), 56.0);
        return pg;
    }
    let mut rows: Vec<(Box<dyn Widget>, f32)> = Vec::new();
    // в мини-менеджере — первые MINI_MAX серверов группы, остальные — в окне VPN: сотни строк в попапе никто не листает, а
    // строить их на каждом кадре — это и был лаг при открытии (неко) / the mini-manager shows the group's first MINI_MAX servers,
    // the rest are in the VPN window: nobody scrolls hundreds of rows in a popup, and building them every frame was the lag on
    // opening (neko)
    const MINI_MAX: usize = 40;
    let order = vpn::order(&g);
    let more = order.len().saturating_sub(MINI_MAX);
    for i in order.into_iter().take(MINI_MAX) {
        let n = &nodes[i];
        if renaming == Some((gid.clone(), Some(i))) {
            rows.push((Box::new(Rectangle::new().width(inner).height(crate::kit::ROW).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
                .align_child(amane::Start, amane::Center).child(rename_row(th, &hov, inner - 16.0))), crate::kit::ROW));
            continue;
        }
        let chosen = gid == sel_gid && sel_i == i as i64;
        let ping = match n.get("ping").and_then(Value::as_i64) { None => String::new(), Some(p) if p < 0 => t("недоступен").to_string(), Some(p) => format!("{p} {}", t("мс")) };
        let traffic = match (n.pointer("/traffic/down").and_then(Value::as_u64), n.pointer("/traffic/up").and_then(Value::as_u64)) {
            (Some(d), Some(u)) if d + u > 0 => format!("↓ {}  ↑ {}", bytes(d), bytes(u)),
            _ => String::new(),
        };
        let kind = match s(n, "proto") { "chain" => t("цепочка").to_string(), "balancer" => t(strategy_name(s(n, "strategy"))).to_string(), "custom" => t("своя конфигурация").to_string(), _ => String::new() };
        // справа — пинг жирно и трафик мелко под ним (макет неко) / on the right, the ping in bold and the traffic small under it
        // (neko's mock-up)
        let mut col: Vec<Box<dyn Widget>> = vec![Box::new(label(ping.clone(), 11.5, if ping == t("недоступен") { th.text_dim.c() } else { th.text.c() }).weight(amane::Weight::Bold))];
        if !traffic.is_empty() {
            col.push(Box::new(label(traffic.clone(), 9.0, th.text_dim.c())));
        }
        let right: Box<dyn Widget> = Box::new(Column::new(col).align(amane::End));
        let subl = kind;
        let id = crate::ui::id(format!("vpn-n-{gid}-{i}"));
        let (g1, name) = (gid.clone(), s(n, "name").to_string());
        let in_draft = draft.is_some();
        let unreachable = n.get("ping").and_then(Value::as_i64) == Some(-1);
        let mut line = Line::new(glyph(n), name).sub(subl).active(chosen).alpha(if unreachable { 0.5 } else { 1.0 });
        line.right = Some(right);
        rows.push((Box::new(line
            .build(th, &hov, id, inner, move |b| match b {
                Button::Right => node_menu_at(g1.clone(), i),
                _ if in_draft => vpn::draft_add(&g1, i),
                _ => vpn::select(&g1, i),
            })), crate::kit::ROW));
    }
    if more > 0 {
        let line = Line::new("open_in_full", format!("{} {more} — {}", t("ещё"), t("в окне VPN")));
        rows.push((Box::new(line.build(th, &hov, "vpn-n-more", inner, |_| crate::apps::open(crate::apps::App::Vpn))), crate::kit::ROW));
    }
    let (c, h) = card(th, inner, rows);
    pg.add(c, h);

    // журнал ядра — только в окне, последние строки / the core log, in the window only, the last lines
    if crate::apps::popup_app().is_none() {
        let log = vpn::log_text();
        let tail: Vec<&str> = log.lines().rev().take(30).collect::<Vec<_>>().into_iter().rev().collect();
        if !tail.is_empty() {
            pg.add(section(th, t("журнал"), None), 22.0);
            let text = tail.join("\n");
            let lh = crate::ui::para_h(&text, 10.0, inner - 24.0, 40);
            pg.add(Rectangle::new().width(inner).height(lh + 20.0).radius(14.0).fill(th.surface.c())
                .padding(Padding { top: 10.0, right: 12.0, bottom: 10.0, left: 12.0 })
                .child(Column::new(children![crate::ui::para(text, 10.0, th.text_dim.c(), inner - 24.0, 40)])), lh + 20.0);
        }
    }
    pg
}

// ── «пуск ⇄ стоп» (неко, 13.11): треугольник растягивается в трапецию и дальше в скруглённый квадрат, обратно — так же. Четыре
//    вершины: правые две у треугольника почти сходятся в остриё, у квадрата расходятся до полной высоты; углы скруглены.
//    Фигура стоит центром масс в середине кнопки — так треугольник не уезжает влево ──
// ── "play ⇄ stop" (neko, 13 Nov): the triangle stretches into a trapezoid and on into a rounded square, and back the same way.
//    Four corners: the right two nearly meet in a tip for the triangle and spread to full height for the square; the corners are
//    rounded. The shape's centre of mass sits in the button's middle, so the triangle doesn't drift left ──
thread_local! {
    // (последнее состояние, ход в начале перехода, когда начался) / (the last state, the progress when the change began, when)
    static PLAY_STOP: std::cell::Cell<(Option<bool>, f32, Option<std::time::Instant>)> = const { std::cell::Cell::new((None, 0.0, None)) };
}

const PLAY_STOP_MS: f32 = 320.0;

// ход: 0 — «пуск», 1 — «стоп» / the progress: 0 is "play", 1 is "stop"
pub(crate) fn play_stop_t(on: bool) -> f32 {
    // для снимков: PRISM_DEMO_PLAYSTOP=0.5 замораживает переход / for screenshots: PRISM_DEMO_PLAYSTOP=0.5 freezes the transition
    static DEMO: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    if let Some(v) = *DEMO.get_or_init(|| std::env::var("PRISM_DEMO_PLAYSTOP").ok().and_then(|v| v.parse().ok())) {
        return v;
    }
    let target = if on { 1.0 } else { 0.0 };
    PLAY_STOP.with(|c| {
        let (last, from, at) = c.get();
        let cur = |from: f32, at: Option<std::time::Instant>| match at {
            Some(a) => {
                let k = (a.elapsed().as_secs_f32() * 1000.0 / PLAY_STOP_MS).min(1.0);
                let e = k * k * (3.0 - 2.0 * k);
                from + (target - from) * e
            }
            None => target,
        };
        match last {
            None => {
                c.set((Some(on), target, None));
                target
            }
            Some(l) if l != on => {
                // переключили — начинаем с того места, где фигура сейчас / toggled: start from where the shape is now
                let prev_target = if l { 1.0 } else { 0.0 };
                let now = match at {
                    Some(a) => {
                        let k = (a.elapsed().as_secs_f32() * 1000.0 / PLAY_STOP_MS).min(1.0);
                        from + (prev_target - from) * (k * k * (3.0 - 2.0 * k))
                    }
                    None => prev_target,
                };
                let start = if crate::motion::reduced() { None } else { Some(std::time::Instant::now()) };
                c.set((Some(on), now, start));
                amane::request_frame();
                if start.is_some() { now } else { target }
            }
            Some(_) => {
                let v = cur(from, at);
                if at.is_some_and(|a| a.elapsed().as_secs_f32() * 1000.0 < PLAY_STOP_MS) {
                    amane::request_frame();
                } else if at.is_some() {
                    c.set((Some(on), target, None));
                }
                v
            }
        }
    })
}

pub(crate) fn play_stop(d: f32, t: f32) -> amane::Path {
    let lerp = |a: f32, b: f32| a + (b - a) * t;
    let s = d * 0.42;
    // треугольник: ширина 0.9, высота 1 (в долях s); квадрат: сторона 0.72 / the triangle: 0.9 wide, 1 tall (in shares of s);
    // the square: 0.72 a side
    let (lx, rx) = (lerp(-0.45 * s, -0.36 * s), lerp(0.45 * s, 0.36 * s));
    let (lh, rh) = (lerp(0.5 * s, 0.36 * s), lerp(0.05 * s, 0.36 * s));
    let rr = lerp(0.16 * s, 0.2 * s);
    let pts = [(lx, -lh), (rx, -rh), (rx, rh), (lx, lh)];
    // центр масс трапеции / the trapezoid's centre of mass
    let (a, b) = (2.0 * lh, 2.0 * rh);
    let cx_rel = (rx - lx) * (a + 2.0 * b) / (3.0 * (a + b));
    let (ox, oy) = (d / 2.0 - (lx + cx_rel), d / 2.0);
    let p: Vec<(f32, f32)> = pts.iter().map(|(x, y)| (x + ox, y + oy)).collect();
    let n = p.len();
    let len = |a: (f32, f32), b: (f32, f32)| ((a.0 - b.0).powi(2) + (a.1 - b.1).powi(2)).sqrt();
    let toward = |v: (f32, f32), to: (f32, f32), dist: f32| {
        let l = len(v, to).max(1e-4);
        (v.0 + (to.0 - v.0) * dist / l, v.1 + (to.1 - v.1) * dist / l)
    };
    let cut = |i: usize| -> ((f32, f32), (f32, f32)) {
        let (pv, v, nx) = (p[(i + n - 1) % n], p[i], p[(i + 1) % n]);
        let r = rr.min(len(pv, v) / 2.0).min(len(v, nx) / 2.0);
        (toward(v, pv, r), toward(v, nx, r))
    };
    let (_, b0) = cut(0);
    let mut path = amane::Path::new().move_to(b0.0, b0.1);
    for k in 1..=n {
        let i = k % n;
        let (a_, b_) = cut(i);
        path = path.line_to(a_.0, a_.1).quad_to(p[i].0, p[i].1, b_.0, b_.1);
    }
    path.close()
}

// подпись для плитки и значка: сервер или состояние / the caption for the tile and the icon: the server or the state
pub fn short() -> (bool, String) {
    let v = Vpn::read();
    let name = vpn::selected(&v.st).map(|n| s(&n, "name").to_string()).unwrap_or_default();
    if v.running {
        (true, name)
    } else {
        (false, if name.is_empty() { t("выключен").to_string() } else { format!("{} · {name}", t("выключен")) })
    }
}
