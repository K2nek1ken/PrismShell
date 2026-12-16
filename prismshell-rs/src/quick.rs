// быстрые панельки по ПКМ на переключателях борда: только то, что нужно посреди игры — включить/выключить, сменить
// сеть или устройство, вписать пароль. В том же стиле, что и менеджеры (заголовок с тумблером, карточка строк с
// плашками-значками, полоски сигнала, заряд), а не голый текстовый список. Данные живые: панелька перерисовывается,
// пока ищутся сети и подключаются устройства
// quick panels from a right click on dashboard toggles: only what you need mid-game: on/off, switch the network or the
// device, type a password. In the managers' style (a heading with a toggle, a card of rows with icon chips, signal bars,
// charge), not a bare text list. The data is live: the panel redraws while networks are found and devices connect

use amane::{
    Center, Horizontal, Keyboard, Key, Layer, LayerWindow, Margin, Rectangle, Row, Service, TextInput, Vertical,
    Widget, Zone, children,
};

use crate::bt::{self, Bt};
use crate::kit::{Line, Page, card, empty_card, icon_btn, mini_switch, page_head, section, signal_bars, text_btn};
use crate::l10n::t;
use crate::net::{self, Net};
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quick {
    Wifi,
    Bt,
}

const W: f32 = 300.0;
const MAX_H: f32 = 460.0;
const NS: &str = "prismshell-quick";

thread_local! {
    // для какой сети открыто поле пароля (новая сеть — пустое поле) / which network the password field is for (a new one: empty)
    static ASKING_FOR: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    // чего ждём, чтобы закрыться самой: сеть, к которой подключаемся, или устройство и нужное состояние
    // what we wait for to close by ourselves: the network being joined, or a device and the wanted state
    static WAIT: std::cell::RefCell<Option<Wait>> = const { std::cell::RefCell::new(None) };
}

#[derive(Clone)]
enum Wait {
    Net(String),
    Dev(String, bool),
}

fn wait_for(w: Wait) {
    WAIT.with(|c| *c.borrow_mut() = Some(w));
}

// дело сделано (подключились / отключились) — панелька больше не нужна; ошибка — остаёмся и показываем её
// the job's done (connected / disconnected): the panel isn't needed any more; an error: stay and show it
fn check_done() -> bool {
    let Some(w) = WAIT.with(|c| c.borrow().clone()) else { return false };
    let done = match &w {
        Wait::Net(ssid) => {
            let n = Net::read();
            if n.pending.is_empty() && n.asking.is_empty() && !n.status.is_empty() && n.status != "…" {
                WAIT.with(|c| *c.borrow_mut() = None);
                return false;
            }
            net::current(&n).is_some_and(|c| &c.ssid == ssid)
        }
        Wait::Dev(mac, want) => {
            let b = Bt::read();
            b.busy != *mac && b.devices.iter().any(|d| &d.mac == mac && d.connected == *want)
        }
    };
    if done {
        WAIT.with(|c| *c.borrow_mut() = None);
    }
    done
}

// открыть у точки на экране (верхний левый угол панельки) / open at a point on screen (the panel's top-left corner)
thread_local! {
    // какую панельку только что закрыло нажатие в борде / which panel a press in the dashboard just closed
    static JUST_CLOSED: std::cell::Cell<Option<(Quick, std::time::Instant)>> = const { std::cell::Cell::new(None) };
}

// нажатие, при котором панелька не была открыта, стирает память / a press with no panel open wipes the memory
pub fn forget() {
    JUST_CLOSED.set(None);
}

// закрыта нажатием в панели под ней (см. menu::dismiss) / closed by a press in the panel under it (see menu::dismiss)
pub fn dismissed(kind: Quick) {
    JUST_CLOSED.set(Some((kind, std::time::Instant::now())));
    close();
}

pub fn open(kind: Quick, x: f32, y: f32) {
    // повторный ПКМ по тому же переключателю закрывает / a second right click on the same toggle closes it
    if Ui::read().quick.is_some_and(|(k, _, _)| k == kind) {
        close();
        return;
    }
    // то же самое, когда нажатие уже успело её закрыть / the same when the press has already closed it
    if let Some((k, at)) = JUST_CLOSED.take() {
        if k == kind && at.elapsed() < std::time::Duration::from_secs(3) {
            return;
        }
    }
    WAIT.with(|c| *c.borrow_mut() = None);
    match kind {
        Quick::Wifi => net::refresh(),
        Quick::Bt => bt::refresh(),
    }
    let mut ui = Ui::write();
    ui.menu = None;
    ui.menu_sub = None;
    crate::motion::go(&mut ui.menu_k, 0.0);
    ui.quick = Some((kind, x, y));
    crate::motion::go(&mut ui.quick_k, 1.0);
}

pub fn close() {
    if !Net::read().asking.is_empty() {
        net::cancel_password();
    }
    let mut ui = Ui::write();
    ui.quick = None;
    crate::motion::go(&mut ui.quick_k, 0.0);
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let ui = Ui::read();
    let k = ui.quick_k.value();
    // ящик закрылся — и панелька с ним / the drawer closed: the panel goes with it
    let Some((kind, x, y)) = ui.quick.filter(|_| ui.dash) else {
        let stale = ui.quick.is_some();
        drop(ui);
        if stale {
            close();
        }
        crate::popup::lowered(NS);
        return crate::popup::idle(NS);
    };
    if check_done() {
        drop(ui);
        close();
        crate::popup::lowered(NS);
        return crate::popup::idle(NS);
    }
    drop(ui);
    let hov = Hover::read();
    let inner = W - 2.0 * crate::kit::DPAD;
    let (pg, typing) = match kind {
        Quick::Wifi => wifi(&th, &hov, inner),
        Quick::Bt => (bluetooth(&th, &hov, inner), false),
    };
    let h = pg.natural().min(MAX_H);
    let (sw, sh) = crate::ui::screen();
    let left = x.min(sw - W - 8.0).max(8.0);
    let top = y.min(sh - h - th.bar_h - 6.0).max(8.0);

    // раскрывается из точки, где нажали плитку / unfolds from the point where the tile was pressed
    let ox = ((x - left) / W).clamp(0.0, 1.0);
    let panel = crate::motion::unfold(Rectangle::new().width(W).height(h).radius(18.0).fill(th.frame.c()).border(1.0, th.line.c())
        .clip()
        .child(pg.finish("quick-page", W, h)), k, ox, 0.0);

    let win = LayerWindow::new()
        .width(W)
        .height(h)
        .anchor_horizontal(Horizontal::Left)
        .anchor_vertical(Vertical::Top)
        .margin(Margin { top: top as i32, right: 0, bottom: 0, left: left as i32 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if typing { Keyboard::Exclusive } else { Keyboard::OnDemand })
        .namespace(NS)
        .on_key(|key| if key == Key::Escape && !crate::menu::esc_first() { close() })
        // нажатие в панельке закрывает меню над ней, но не её саму / a press in the panel closes a menu over it, not the panel
        .on_press(|_| crate::menu::dismiss(true))
        .child(panel);
    crate::popup::raise(NS, win)
}

// ─── Wi-Fi ───
fn wifi(th: &Theme, hov: &Hover, inner: f32) -> (Page, bool) {
    let n = Net::read();
    let mut pg = Page::new();
    let cur = net::current(&n).cloned();
    let sub = if !n.enabled { t("выключен").to_string() } else if let Some(c) = &cur { c.ssid.clone() } else { crate::net::not_connected(&n) };
    pg.add(page_head(th, "Wi-Fi", &sub, vec![Box::new(icon_btn(th, hov, "quick-wifi-refresh", "refresh", false, net::refresh))],
        Some(mini_switch(th, "quick-wifi-sw", n.enabled, net::toggle))), 32.0);

    if !n.status.is_empty() {
        let color = if n.status == "…" { th.text_dim.c() } else { th.danger.c() };
        // ошибка может быть длинной — переносим / an error can be long, so it wraps
        pg.add(crate::ui::para(n.status.clone(), 11.0, color, inner, 4), 16.0);
    }

    // пароль прямо здесь, без большого менеджера / the password right here, without the big manager
    if !n.asking.is_empty() {
        let ssid = n.asking.clone();
        ASKING_FOR.with(|a| {
            let mut a = a.borrow_mut();
            if *a != ssid {
                *a = ssid.clone();
                TextInput::set_text("quick-pw", "");
                crate::qs::focus_once("quick-pw");
            }
        });
        let (s1, s2) = (ssid.clone(), ssid.clone());
        pg.add(crate::ui::para(format!("{}{ssid}", t("пароль для ")), 12.0, th.text.c(), inner, 2), 16.0);
        pg.add(crate::qs::pw_field(th, "quick-pw", crate::qs::focus_if(TextInput::new("quick-pw"), "quick-pw")
            .on_submit(move |pw| {
                wait_for(Wait::Net(s1.clone()));
                net::connect(&s1, &pw)
            }), inner, t("пароль")), 36.0);
        pg.add(Row::new(children![
            text_btn(th, hov, "quick-pw-ok", "", t("подключиться"), true, move || {
                wait_for(Wait::Net(s2.clone()));
                net::connect(&s2, &TextInput::text("quick-pw"));
                TextInput::set_text("quick-pw", "");
            }),
            text_btn(th, hov, "quick-pw-cancel", "", t("отмена"), false, net::cancel_password),
        ]).gap(8.0).height(34.0), 34.0);
        return (pg, true);
    }
    ASKING_FOR.with(|a| a.borrow_mut().clear());

    if !n.enabled {
        pg.add(empty_card(th, inner, "wifi", t("Wi-Fi выключен")), 56.0);
        return (pg, false);
    }
    // текущая сверху, дальше по силе сигнала; шесть штук — для быстрого выбора хватает
    // the current one on top, then by signal strength; six is enough for a quick pick
    let mut nets: Vec<net::Wifi> = n.nets.clone();
    nets.sort_by_key(|w| (!w.active, std::cmp::Reverse(w.signal)));
    nets.truncate(6);
    let pending = n.pending.clone();
    drop(n);
    pg.add(section(th, t("сети рядом"), None), 22.0);
    if nets.is_empty() {
        pg.add(empty_card(th, inner, "wifi", t("сетей не видно — обнови список")), 56.0);
        return (pg, false);
    }
    let rows: Vec<(Box<dyn Widget>, f32)> = nets.iter().map(|wf| {
        let state = if wf.active { t("подключено") } else if pending == wf.ssid { t("подключаюсь…") } else if wf.saved { t("сохранена") }
            else if wf.secure { t("нужен пароль") } else { t("открытая") };
        let sub = [state, crate::qs::band(wf.freq)].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" · ");
        let mut right: Vec<Box<dyn Widget>> = Vec::new();
        if wf.secure && !wf.active {
            right.push(Box::new(icon("lock", 9.0, th.text_dim.c())));
            right.push(Box::new(gap(6.0, 1.0)));
        }
        right.push(Box::new(signal_bars(th, wf.signal, wf.active)));
        let w1 = wf.clone();
        let id = crate::ui::id(format!("quick-wifi-{}", wf.ssid));
        (Box::new(Line::new("wifi", wf.ssid.clone()).sub(sub).active(wf.active).quiet(!wf.active && !wf.saved).alpha(0.45 + 0.55 * wf.signal as f32 / 100.0)
            .right(Row::new(right).align(Center))
            .build(th, hov, id, inner, move |_| if !w1.active {
                if !w1.secure || w1.saved { wait_for(Wait::Net(w1.ssid.clone())) }
                net::choose(&w1)
            })) as Box<dyn Widget>, crate::kit::ROW)
    }).collect();
    let (c, h) = card(th, inner, rows);
    pg.add(c, h);
    (pg, false)
}

// ─── Bluetooth ───
fn bluetooth(th: &Theme, hov: &Hover, inner: f32) -> Page {
    let b = Bt::read();
    let mut pg = Page::new();
    let connected = b.devices.iter().filter(|d| d.connected).count();
    let sub = if !b.present { t("нет адаптера").to_string() } else if !b.powered { t("выключен").to_string() }
        else if connected > 0 { format!("{}{connected}", t("подключено: ")) } else { t("ничего не подключено").to_string() };
    pg.add(page_head(th, "Bluetooth", &sub, vec![Box::new(icon_btn(th, hov, "quick-bt-refresh", "refresh", false, bt::refresh))],
        Some(mini_switch(th, "quick-bt-sw", b.powered, bt::toggle))), 32.0);
    if !b.powered {
        pg.add(empty_card(th, inner, "bluetooth", t("Bluetooth выключен")), 56.0);
        return pg;
    }
    let mut devs = b.devices.clone();
    devs.sort_by_key(|d| !d.connected);
    let busy = b.busy.clone();
    drop(b);
    pg.add(section(th, t("устройства"), None), 22.0);
    if devs.is_empty() {
        pg.add(empty_card(th, inner, "bluetooth", crate::l10n::v("сопряжённых устройств нет", "сопряжённых устройств нет. bluetooth пока ни с кем не знаком.")), 56.0);
        return pg;
    }
    let rows: Vec<(Box<dyn Widget>, f32)> = devs.iter().map(|d| {
        let state = if busy == d.mac { crate::l10n::v("подождите…", "секунду…") } else if d.connected { t("подключено") } else { t("сопряжено") };
        let right: Box<dyn Widget> = match d.battery {
            Some(p) => Box::new(Row::new(children![
                icon(if p <= 20 { "battery_alert" } else if p >= 80 { "battery_full" } else { "battery_3" }, 10.0, if p <= 20 { th.danger.c() } else { th.text_dim.c() }),
                gap(4.0, 1.0),
                label(format!("{p}%"), 10.0, th.text_dim.c()),
            ]).align(Center)),
            None if d.connected => Box::new(icon("check", 11.0, th.accent.c())),
            None => Box::new(gap(1.0, 1.0)),
        };
        let d1 = d.clone();
        let id = crate::ui::id(format!("quick-bt-{}", d.mac));
        let mut line = Line::new(bt::kind_glyph(&d.kind), d.name.clone()).sub(state).active(d.connected);
        line.right = Some(right);
        (Box::new(line.build(th, hov, id, inner, move |_| {
            wait_for(Wait::Dev(d1.mac.clone(), !d1.connected));
            bt::choose(&d1)
        })) as Box<dyn Widget>, crate::kit::ROW)
    }).collect();
    let (c, h) = card(th, inner, rows);
    pg.add(c, h);
    pg
}
