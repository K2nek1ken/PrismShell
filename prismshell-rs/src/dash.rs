// дашборд — «ящик» из верхней рамки по центру, как Dashboard.qml в старом шелле. Открывается, если подвести курсор
// к верху экрана (полоска-ловушка 320 px по центру) или хоткеем (`prismshell ipc dashboard` — тогда держится, пока не
// уведут курсор и не нажмут Esc). Вкладки сверху, страницы едут вбок; клавиши: A/D или ←/→ — вкладки, Esc — закрыть.
// Колесо над вкладками тоже листает. Главная — спокойная: приветствие, переключатели, календарь и уведомления; плеер и
// погода — на своих вкладках, нагрузка — в мониторе на панели
// the dashboard: a "drawer" from the middle of the top frame, like Dashboard.qml in the old shell. It opens when the cursor reaches
// the top of the screen (a 320 px catch strip in the middle) or by a hotkey (`prismshell ipc dashboard`, which keeps it open until
// the cursor leaves and Esc is pressed). Tabs on top, pages slide sideways; keys: A/D or ←/→ switch tabs, Esc closes.
// The wheel over the tabs flips too. Home is calm: a greeting, the toggles, the calendar and the notifications; the player and
// the weather have their own tabs, the load lives in the bar's monitor

use std::time::{Duration, Instant};

use amane::{
    Arc, Canvas, Cap, Center, Color, Column, Cpu, Full, InputArea, Key, Keyboard, Layer,
    LayerWindow, Margin, Memory, Notifications, Padding, Parent, Pointer, Rectangle, Row, Service, Shape, Stack, Vertical, Widget,
    Zone, children,
};

use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{Corner, ear, gap, icon, label};
use crate::weather::{self, Weather};

const W: f32 = 900.0; // ширина содержимого / content width
const H: f32 = 392.0; // высота содержимого / content height
const BIG_R: f32 = 28.0;
const TABS_H: f32 = 62.0;
const PAD: f32 = 16.0;
const GAP: f32 = 8.0;
const TRIGGER_W: f32 = 320.0;
const CLOSE_DELAY: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Home,
    Player,
    Weather,
}

impl Tab {
    fn glyph(self) -> &'static str {
        match self {
            Tab::Home => "dashboard",
            Tab::Player => "music",
            Tab::Weather => "w_partly",
        }
    }
    fn title(self) -> &'static str {
        match self {
            Tab::Home => t("Главная"),
            Tab::Player => t("Плеер"),
            Tab::Weather => t("Погода"),
        }
    }
    fn key(self) -> &'static str {
        match self {
            Tab::Home => "home",
            Tab::Player => "player",
            Tab::Weather => "weather",
        }
    }
}

// какие вкладки показывать — из настроек старого шелла (dashTabs), из тех, что уже переехали
// which tabs to show: from the old shell's settings (dashTabs), out of those already moved over
fn tabs() -> Vec<Tab> {
    let on = crate::theme::dash_tabs();
    let all = [Tab::Home, Tab::Player, Tab::Weather];
    let r: Vec<Tab> = all.into_iter().filter(|t| on.is_empty() || on.iter().any(|k| k == t.key())).collect();
    if r.is_empty() { vec![Tab::Home] } else { r }
}

// ─── открыт/закрыт: курсор над ящиком держит его, ушёл — закрыть через 150 мс ───
// ─── open/closed: the cursor over the drawer keeps it, leaving closes it after 150 ms ───
pub struct DashHover {
    hovered: bool,
    close_at: Option<Instant>,
}

impl Service for DashHover {
    fn new() -> Self {
        DashHover { hovered: false, close_at: None }
    }
    fn interval() -> Duration {
        Duration::from_millis(50)
    }
    fn update(&mut self) -> bool {
        if let Some(at) = self.close_at {
            if !self.hovered && Instant::now() >= at {
                self.close_at = None;
                let mut ui = Ui::write();
                // открыто меню (например, дня календаря) — ящик держим / a menu is open (a calendar day's, say): keep the drawer
                if ui.dash && !ui.dash_pinned && ui.menu.is_none() && ui.quick.is_none() {
                    ui.dash = false;
                    crate::motion::go(&mut ui.dash_k, 0.0);
                }
            }
        }
        false
    }
}

fn hover(inside: bool) {
    let mut h = DashHover::write();
    h.hovered = inside;
    h.close_at = if inside { None } else { Some(Instant::now() + CLOSE_DELAY) };
    drop(h);
    if !inside {
        // хоткей держит ящик, пока курсор не побывал над ним и не ушёл / the hotkey holds the drawer until the cursor has been over it and left
        Ui::write().dash_pinned = false;
    }
}

fn open() {
    let mut ui = Ui::write();
    if !ui.dash {
        ui.close_all();
        ui.dash = true;
        crate::motion::go(&mut ui.dash_k, 1.0);
    }
}

pub fn close() {
    let mut ui = Ui::write();
    ui.dash = false;
    ui.dash_pinned = false;
    crate::motion::go(&mut ui.dash_k, 0.0);
}

// хоткей: открыть и держать / закрыть / the hotkey: open and hold / close
pub fn toggle() {
    let mut ui = Ui::write();
    if ui.dash {
        ui.dash = false;
        ui.dash_pinned = false;
        crate::motion::go(&mut ui.dash_k, 0.0);
    } else {
        ui.close_all();
        ui.dash = true;
        ui.dash_pinned = true;
        crate::motion::go(&mut ui.dash_k, 1.0);
    }
}

fn set_tab(i: usize) {
    let mut ui = Ui::write();
    ui.dash_tab = i;
    // страницы листаются пружиной / the pages flip on a spring
    crate::motion::spring_to(&mut ui.dash_slide, i as f32);
}

fn step(d: i32) {
    let n = tabs().len() as i32;
    let cur = Ui::read().dash_tab as i32;
    set_tab(((cur + d).rem_euclid(n)) as usize);
}

fn on_key(k: Key) {
    match k {
        Key::Left => step(-1),
        Key::Right => step(1),
        Key::Escape => if !crate::menu::esc_first() { close() },
        Key::Character(c) if c == 'a' || c == 'ф' => step(-1),
        Key::Character(c) if c == 'd' || c == 'в' => step(1),
        // пробел на вкладке «Плеер» — пауза и продолжение (неко, 16.12) / Space on the "Player" tab: pause and resume
        Key::Space | Key::Character(' ') if tabs().get(Ui::read().dash_tab) == Some(&Tab::Player) => crate::now::toggle(),
        _ => {}
    }
}

// на видимой странице какого-нибудь экрана есть полноэкранное окно / some screen's visible page has a fullscreen window
fn fullscreen_shown() -> bool {
    let m = crate::mango::Mango::read();
    m.clients.iter().any(|c| c.fullscreen && !c.minimized
        && m.tags.get(&c.monitor).is_some_and(|tags| tags.iter().any(|t| t.active && c.tags.contains(&t.index))))
}

// полоска-ловушка у верхнего края / the catch strip at the top edge
pub fn trigger() -> LayerWindow {
    let th = Theme::read();
    LayerWindow::new()
        .width(TRIGGER_W)
        .height(th.frame_t + 2.0)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("prismshell-dash-trigger")
        // поверх полноэкранного окна (игра, видео) край не открывает борд — только Super+S (неко: в osu! касание верхнего края
        // открывало борд) / over a fullscreen window (a game, a video) the edge doesn't open the board, only Super+S does (neko:
        // in osu! touching the top edge opened the board)
        .child(Rectangle::new().width(Parent).height(Parent).on_hover(|inside| if inside && !fullscreen_shown() { open() }))
}

pub fn view() -> LayerWindow {
    let th = crate::glass::themed(&Theme::read());
    let ui = Ui::read();
    let k = ui.dash_k.value();
    let r = th.frame_r;
    if !ui.dash && k < 0.01 {
        return crate::popup::park(base_window(&th, r, false, false));
    }
    // пружина не выше окна борда / the spring never past the dashboard's window
    let hh = H * k.min(1.0);
    let rr = r.min(hh / 2.0);
    let cur = BIG_R.min(hh / 2.0);
    let hov = Hover::read();
    let list = tabs();
    let tab = ui.dash_tab.min(list.len() - 1);
    let slide = ui.dash_slide.value();

    // вкладки / the tabs
    let tw = W / list.len() as f32;
    let mut tab_row: Vec<Box<dyn Widget>> = Vec::new();
    for (i, tb) in list.iter().enumerate() {
        let on = i == tab;
        let id = crate::ui::id(format!("dash-tab-{i}"));
        // вкладка — значок и слово в одну строку; текущая — на акцентной таблетке (активное — акцентом), остальные — тихие
        // a tab is the icon and the word in one line; the current one sits on an accent pill (active is the accent), the rest
        // are quiet
        let ink = if on { th.on_accent.c() } else { th.text.c() };
        let pw = crate::ui::icon_side(tb.glyph(), 13.0) + 8.0 + crate::ui::text_width(tb.title(), 12.5) + 36.0;
        tab_row.push(Box::new(
            Rectangle::new().width(tw).height(44.0).align_child(Center, Center)
                .child(Rectangle::new().width(pw).height(36.0).radius(amane::Own(18.0))
                    .fill(if on { th.accent.c() } else if hov.is(id) { th.surface_hi.c() } else { Color::TRANSPARENT })
                    .align_child(Center, Center).cursor(Pointer)
                    .on_hover(move |inside| Hover::set(id, inside))
                    .on_click(move |_| set_tab(i))
                    .child(Row::new(children![
                        icon(tb.glyph(), 13.0, if on { th.on_accent.c() } else { th.accent.c() }),
                        gap(8.0, 1.0),
                        label(tb.title(), 12.5, ink).weight(if on { amane::Weight::Bold } else { crate::theme::base_weight() }),
                    ]).align(Center))),
        ));
    }

    // страницы в ряд, сдвигаются на текущую / pages in a row, shifted to the current one
    let ph = H - TABS_H - 12.0;
    // рисуем только видимые страницы (во время перелистывания — две соседние) / only the visible pages are drawn (two neighbours while flipping)
    let pages: Vec<Box<dyn Widget>> = list.iter().enumerate().map(|(i, tb)| -> Box<dyn Widget> {
        if (i as f32 - slide).abs() >= 1.0 {
            return Box::new(Rectangle::new().width(W).height(ph));
        }
        match tb {
            Tab::Home => Box::new(home(&th, &ui, &hov, W, ph)),
            Tab::Player => Box::new(player_page(&th, &hov, W, ph)),
            Tab::Weather => Box::new(weather_page(&th, W, ph)),
        }
    }).collect();
    let strip = Rectangle::new().width(W).height(ph).clip()
        .child(Rectangle::new().width(W * list.len() as f32).height(ph).translate((-slide * W).round(), 0.0)
            .child(Row::new(pages).width(W * list.len() as f32).height(ph)));

    let content = Column::new(children![
        gap(1.0, 6.0),
        // колесо над вкладками листает страницы / the wheel over the tabs flips pages
        Rectangle::new().width(W).height(44.0).on_scroll(|sc| { let n = crate::ui::steps("dash-tabs", sc.y); if n != 0 { step(n.signum()) } }).child(Row::new(tab_row).width(W).height(44.0)),
        gap(1.0, 12.0),
        strip,
    ]).width(W);

    let body = Rectangle::new()
        .width(W)
        .height(hh)
        .radius_bottom_left(cur)
        .radius_bottom_right(cur)
        .clip()
        .align_child(amane::Start, amane::End);
    let inner = Rectangle::new().width(W).height(H).opacity(((k - 0.15) / 0.6).clamp(0.0, 1.0))
        .on_move(|p| {
            DASH_PTR.with(|c| c.set((p.x, p.y)));
            crate::music::set_anchor(pointer_anchor);
        })
        .child(content);
    // стекло: у верхней рамки однотонно, свечение — внизу посередине / glass: solid by the top frame, the glow at the bottom middle
    let body = crate::glass::dress_grow(&th, body, W, hh, H, ((crate::ui::screen().0 - W) / 2.0, th.frame_t), crate::glass::Spot::Bottom, inner);

    let row = Row::new(children![ear(&th, rr, Corner::TopRight), body, ear(&th, rr, Corner::TopLeft)]).align(amane::Start);
    let pinned = ui.dash_pinned;
    let open_now = ui.dash;
    drop(ui);

    base_window(&th, r, open_now, pinned)
        .input_region(vec![InputArea { x: (r - rr) as i32, y: 0, width: (W + 2.0 * rr) as i32, height: hh.ceil().max(1.0) as i32 }])
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: r - rr })
                .on_hover(hover)
                .child(row),
        )
}

// окно борда — одно и то же открытым и закрытым (закрытое лишь пустое), чтобы не пересоздавать буферы
// the dashboard window, the same open and closed (closed it's just empty), so the buffers aren't remade
fn base_window(th: &Theme, r: f32, open_now: bool, _pinned: bool) -> LayerWindow {
    LayerWindow::new()
        .width(W + 2.0 * r)
        .height(H)
        .anchor_vertical(Vertical::Top)
        .margin(Margin { top: th.frame_t as i32, right: 0, bottom: 0, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if !open_now { Keyboard::None } else { Keyboard::Exclusive })
        .namespace("prismshell-dash")
        .on_key(on_key)
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
}

// где курсор в ящике — для меню по ПКМ (ящик по центру верха экрана) / where the cursor is in the drawer, for right-click menus (the drawer sits top-centre)
thread_local! {
    static DASH_PTR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
}

// быстрая панелька чуть ниже и левее курсора / the quick panel a little below and left of the cursor
fn quick_here(kind: crate::quick::Quick) {
    let (px, py) = DASH_PTR.with(|c| c.get());
    let (sw, _) = crate::ui::screen();
    let ft = Theme::read().frame_t;
    crate::quick::open(kind, (sw - W) / 2.0 + px - 40.0, ft + py + 14.0);
}

fn pointer_anchor() -> crate::menu::Anchor {
    let (px, py) = DASH_PTR.with(|c| c.get());
    let (sw, sh) = crate::ui::screen();
    let ft = Theme::read().frame_t;
    crate::menu::Anchor::BottomLeft { left: (sw - W) / 2.0 + px, bottom: sh - (ft + py), screen_w: sw }
}

// ─── плеер: что играет и очередь — тот же код, что в приложении «Музыка» ───
// ─── the player: what's playing and the queue, the same code as the "Music" app ───
// Сам плеер — без подложки: это главное на вкладке, его не от чего отделять. Подложка — у очереди: она побочная.
// Очередь прячется (кнопка в углу, ПКМ по плееру, настройки) и сама прячется, когда в ней один трек — тогда плеер на всю вкладку.
// The player itself has no backing: it's the main thing on the tab, there's nothing to set it apart from. The queue has the
// backing: it's secondary. The queue can be hidden (the corner button, right-clicking the player, settings) and hides itself
// with a single track in it; then the player takes the whole tab.
pub(crate) fn queue_shown(th: &Theme) -> bool {
    let n = crate::mpd::Mpd::read().queue.len();
    th.b("playerQueue", true) && !(th.b("playerQueueAuto", true) && n <= 1)
}

pub(crate) fn toggle_queue() {
    let on = Theme::read().b("playerQueue", true);
    crate::theme::set_setting("playerQueue", serde_json::json!(!on));
}

fn player_page(th: &Theme, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let inner = w - PAD * 2.0;
    let shown = queue_shown(th);
    // одна очередь из одного трека — прячется сама, кнопка тогда ничего не покажет: её и не рисуем
    // a queue of one track hides itself, the button would show nothing then, so it isn't drawn
    let forced = th.b("playerQueue", true) && !shown;
    let corner = |pw: f32| -> Box<dyn Widget> {
        if forced {
            return Box::new(gap(1.0, 1.0));
        }
        Box::new(Rectangle::new().width(pw).height(40.0).padding(Padding { top: 6.0, right: 6.0, bottom: 0.0, left: 0.0 })
            .align_child(amane::End, amane::Start)
            .child(crate::kit::icon_btn(th, hov, "dash-queue", "queue", shown, toggle_queue)))
    };
    // очередь выезжает справа, плеер перетекает из широкого вида в узкий (неко, 15.11: «нет анимации, когда переходишь от
    // вида с очередью в полноразмерный»). Вид плеера по ширине меняется скачком, поэтому оба вида рисуются поверх друг друга
    // и сменяются прозрачностью, пока идёт переход / the queue slides in from the right and the player flows from the wide
    // layout into the narrow one (neko, 15 Nov: "no animation going from the queue view to the full-size one"). The player's
    // layout jumps with width, so both layouts are drawn over each other and swap by opacity while the change runs
    let k = crate::motion::morph("dash-queue-k", shown).clamp(0.0, 1.0);
    let left_w = 360.0;
    let qw = inner - left_w - GAP;
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    if k < 0.999 {
        layers.push(Box::new(Rectangle::new().width(inner).height(h).opacity(1.0 - k)
            .child(crate::music::now_playing(th, hov, inner, h))));
    }
    if k > 0.001 {
        // узкий плеер съезжает от середины к левому краю / the narrow player slides from the middle to the left edge
        let from = (inner - left_w) / 2.0;
        layers.push(Box::new(Rectangle::new().width(left_w).height(h).opacity(k).translate(from * (1.0 - k), 0.0)
            .child(crate::music::now_playing(th, hov, left_w, h))));
        layers.push(Box::new(Rectangle::new().width(qw).height(h).opacity(k).translate(left_w + GAP + 40.0 * (1.0 - k), 0.0)
            .child(card(th, qw, h).child(crate::music::queue_with_open(th, hov, qw - 24.0, h - 24.0, || {
                close();
                crate::music::open(None);
            })))));
    }
    // кнопка — в углу плеера, где бы он ни был / the button sits in the player's corner, wherever it is
    let pw = inner + (left_w - inner) * k;
    layers.push(Box::new(Rectangle::new().width(pw).height(40.0).child(Row::new(vec![corner(pw)]))));
    let body: Box<dyn Widget> = Box::new(Rectangle::new().width(inner).height(h).child(Stack::new(layers)));
    Rectangle::new().width(w).height(h).padding(Padding { top: 0.0, right: PAD, bottom: 0.0, left: PAD }).child(Row::new(vec![body]))
}

// ─── общие детали страниц / shared page parts ───

fn card(th: &Theme, w: f32, h: f32) -> Rectangle {
    // без обводки — залитая тоном, как карточки мини-менеджеров (13.11: «чтобы борд не выделялся»)
    // no outline, filled with a tone like the mini-managers' cards (13 Nov: "so the board doesn't stand out")
    Rectangle::new().width(w).height(h).radius(amane::Own(20.0)).fill(th.surface.c()).padding(12.0).clip()
}

fn centered(w: f32, h: f32, child: impl Widget + 'static) -> Rectangle {
    Rectangle::new().width(w).height(h).align_child(Center, Center).child(child)
}

// ─── главная / home ───

// главная: плотно, без плеера (у него своя вкладка и экран блокировки). Сверху — часы и дата, погода, быстрые
// переключатели, ты; снизу — календарь, система (нагрузка, сеть), последние уведомления
// home: dense, without the player (it has its own tab and the lock screen). On top: the clock and date, the weather, quick
// toggles, you; below: the calendar, the system (load, network), the latest notifications
fn home(th: &Theme, ui: &Ui, hov: &Hover, w: f32, h: f32) -> Rectangle {
    let inner = w - PAD * 2.0;
    let head_h = 64.0;
    let bot_h = h - head_h - GAP;

    // ── шапка: приветствие, дата, погода одной строкой; справа — переключатели ──
    // ── the header: a greeting, the date and the weather in one line; the toggles on the right ──
    let (wd, day, month, _) = crate::desk_w::date_parts();
    let date = if crate::l10n::english() { format!("{wd}, {month} {day}") } else { format!("{wd}, {day} {month}") };
    let hello = {
        use chrono::Timelike;
        match chrono::Local::now().hour() {
            5..=11 => t("доброе утро"),
            12..=17 => t("добрый день"),
            18..=23 => t("добрый вечер"),
            _ => t("доброй ночи"),
        }
    };
    let wx = Weather::read();
    let mut sub: Vec<Box<dyn Widget>> = vec![Box::new(label(date, 13.0, th.text_dim.c()))];
    if wx.ok {
        // погода — ссылка на свою вкладку / the weather links to its own tab
        let id = "dash-wx";
        let wx_text = format!("{}° · {}", wx.now.temp, weather::describe(wx.now.code));
        let ww = crate::ui::icon_side("sunny", 13.0) + 6.0 + crate::ui::text_width(&wx_text, 13.0) + 14.0;
        sub.push(Box::new(gap(8.0, 1.0)));
        sub.push(Box::new(Rectangle::new().width(ww).height(22.0).radius(11.0).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 6.0 })
            .fill(if hov.is(id) { th.hover() } else { Color::TRANSPARENT })
            .align_child(amane::Start, Center).cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(|_| {
                let i = tabs().iter().position(|t| *t == Tab::Weather);
                if let Some(i) = i { set_tab(i) }
            })
            .child(Row::new(children![
                icon(weather::icon_for(wx.now.code, !wx.now.is_day), 13.0, th.accent.c()),
                gap(6.0, 1.0),
                label(wx_text, 13.0, th.text_dim.c()),
            ]).align(Center))));
    }
    drop(wx);

    // быстрые переключатели — таблетки «значок + слово»; ПКМ — мини-менеджер (выбрать сеть / устройство)
    // quick toggles: "icon + word" pills; right click opens a mini-manager (pick a network / device)
    let (wifi_on, bt_on, bt_present) = {
        let n = crate::net::Net::read();
        let w_on = n.enabled;
        drop(n);
        let b = crate::bt::Bt::read();
        (w_on, b.powered, b.present)
    };
    let dnd = crate::notif::NotifUi::read().dnd;
    let caf = crate::idle::caffeine_on();
    let tg = |id: &'static str, glyph: &'static str, name: &str, on: bool, f: fn()| -> (Box<dyn Widget>, f32) {
        let quick: Option<fn()> = match id {
            "dash-t-wifi" => Some(|| quick_here(crate::quick::Quick::Wifi)),
            "dash-t-bt" => Some(|| quick_here(crate::quick::Quick::Bt)),
            "dash-t-caf" => Some(|| crate::objects::caffeine(pointer_anchor())),
            _ => None,
        };
        let bw = crate::ui::icon_side(glyph, 13.0) + 8.0 + crate::ui::text_width(name, 12.0) + 32.0;
        (Box::new(Rectangle::new().width(bw).height(40.0).radius(20.0)
            // включено — акцент, выключено — серая, как кнопки менеджеров / on: the accent, off: grey, like the managers' buttons
            .fill(if on { th.accent.c() } else if hov.is(id) { th.text.a(0.16) } else { th.surface_hi.c() })
            .cursor(Pointer).align_child(Center, Center)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |b| match (b, quick) {
                (amane::Button::Right, Some(q)) => q(),
                _ => f(),
            })
            .child(Row::new(children![
                icon(glyph, 13.0, if on { th.on_accent.c() } else { th.text_dim.c() }),
                gap(8.0, 1.0),
                label(name.to_string(), 12.0, if on { th.on_accent.c() } else { th.text.c() }),
            ]).align(Center))), bw)
    };
    let mut toggles = vec![tg("dash-t-wifi", "wifi", "Wi-Fi", wifi_on, crate::net::toggle)];
    if bt_present {
        toggles.push(tg("dash-t-bt", "bluetooth", "Bluetooth", bt_on, crate::bt::toggle));
    }
    // VPN — рядом с Wi-Fi и Bluetooth (неко: «в игре это важно»), только если он не выключен и серверы есть / the VPN next to
    // Wi-Fi and Bluetooth (neko: "it matters in games"), only if it isn't turned off and there are servers
    let vpn_show = th.b("vpnEnabled", true) && !crate::vpn::groups(&crate::vpn::Vpn::read().st).is_empty();
    if vpn_show {
        let on = crate::vpn::Vpn::read().running;
        toggles.push(tg("dash-t-vpn", "vpn", "VPN", on, crate::vpn::toggle));
    }
    toggles.push(tg("dash-t-dnd", if dnd { "bell_off" } else { "bell" }, t("тишина"), dnd, crate::notif::toggle_dnd));
    toggles.push(tg("dash-t-caf", if caf { "eye" } else { "moon" }, t("не гасить"), caf, crate::idle::toggle_caffeine));
    let tog_w: f32 = toggles.iter().map(|(_, w)| *w).sum::<f32>() + 8.0 * (toggles.len() as f32 - 1.0);
    let toggles = Row::new(toggles.into_iter().map(|(b, _)| b).collect()).gap(8.0).align(Center);

    let head = Row::new(children![
        Rectangle::new().width(inner - tog_w - GAP).height(head_h).align_child(amane::Start, Center)
            .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 6.0 })
            .child(Column::new(children![
                crate::ui::heading(format!("{hello}, {}", crate::theme::user_name()), 20.0, th.text.c()),
                Row::new(sub).align(Center),
            ]).gap(4.0)),
        gap(GAP, 1.0),
        Rectangle::new().width(tog_w).height(head_h).align_child(amane::End, Center).child(toggles),
    ]).height(head_h);

    // ── календарь и уведомления; система — только если включена в настройках (по умолчанию — в мониторе на панели) ──
    // ── the calendar and the notifications; the system only if switched on (by default it lives in the bar's monitor) ──
    let cal_w = 330.0;
    let cal = card(th, cal_w, bot_h).child(calendar(th, hov, ui.cal_shift, cal_w - 24.0));

    let with_sys = th.b("dashSystem", false);
    let sys_w = if with_sys { 236.0 } else { 0.0 };
    let sys: Box<dyn Widget> = if with_sys {
        let cpu = Cpu::read().percent() as f32 / 100.0;
        let mem = Memory::read().percent() as f32 / 100.0;
        let (disk, temp) = {
            let s = crate::sysinfo::SysInfo::read();
            (s.disk, s.temp)
        };
        let g = |v: f32, glyph: &'static str, cap: String, color: Color| -> Box<dyn Widget> {
            Box::new(Column::new(children![
                centered((sys_w - 24.0) / 2.0, 54.0, gauge(th, 54.0, v, glyph, color)),
                centered((sys_w - 24.0) / 2.0, 18.0, label(cap, 10.0, th.text_dim.c())),
            ]).gap(4.0))
        };
        Box::new(Row::new(children![
            card(th, sys_w, bot_h).cursor(Pointer).on_click(|_| { close(); crate::sysmon::toggle(); }).align_child(Center, Center).child(Column::new(children![
                Row::new(vec![
                    g(cpu, "memory", format!("{}{}%", t("ЦП "), (cpu * 100.0).round() as i32), th.accent.c()),
                    g(mem, "ram", format!("{}{}%", t("память "), (mem * 100.0).round() as i32), crate::theme::accent2(th)),
                ]),
                gap(1.0, 14.0),
                Row::new(vec![
                    g(disk, "hdd", format!("{}{}%", t("диск "), (disk * 100.0).round() as i32), th.accent.c()),
                    g((temp / 100.0).clamp(0.0, 1.0), "thermo", format!("{}°", temp.round() as i32), if temp > 85.0 { th.danger.c() } else { crate::theme::accent2(th) }),
                ]),
            ])),
            gap(GAP, 1.0),
        ]))
    } else {
        Box::new(gap(1.0, 1.0))
    };

    // последние уведомления / the latest notifications
    let nw = inner - cal_w - GAP - if with_sys { sys_w + GAP } else { 0.0 };
    let list = Notifications::read();
    let total = list.list().len();
    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(Row::new(children![
        label(t("уведомления"), 12.0, th.text.c()).weight(amane::Weight::Bold),
        gap(8.0, 1.0),
        label(if total > 0 { total.to_string() } else { String::new() }, 12.0, th.text_dim.c()),
        gap(Parent, 1.0),
        label(if total > 0 { t("все →") } else { "" }, 12.0, th.text_dim.c()),
    ]).width(nw - 24.0).height(24.0).align(Center))];
    if total == 0 {
        rows.push(Box::new(centered(nw - 24.0, bot_h - 60.0, Column::new(children![
            centered(nw - 24.0, 28.0, icon(if crate::notif::NotifUi::read().dnd { "bell_off" } else { "bell" }, 20.0, th.text_dim.a(0.6))),
            centered(nw - 24.0, 20.0, label(crate::l10n::v("тихо — новых нет", "новых нет. все молчат."), 12.0, th.text_dim.c())),
        ]).gap(8.0))));
    } else {
        // карточки уведомлений растут под текст (заголовок до двух строк, текст — одна), сколько влезет
        // notification cards grow to their text (a title up to two lines, the body one), as many as fit
        let tw = nw - 24.0 - 24.0;
        let mut left = bot_h - 24.0 - 24.0;
        for n in list.list().iter().rev() {
            let app = crate::ui::para(crate::notif::plain(n.app_name()), 10.0, th.accent.c(), tw, 1);
            let sum = crate::ui::para_b(crate::notif::plain(n.summary()), 12.0, th.text.c(), tw, 2);
            let body_text = crate::notif::plain(n.body()).replace('\n', " ");
            let body = crate::ui::para(body_text.clone(), 11.0, th.text_dim.c(), tw, 1);
            let fixed = |r: &Rectangle| match r.height() { amane::Size::Fixed(h) => h, _ => 0.0 };
            let mut h = fixed(&app) + 2.0 + fixed(&sum) + 20.0;
            let mut col: Vec<Box<dyn Widget>> = vec![Box::new(app), Box::new(sum)];
            if !body_text.trim().is_empty() {
                h += 2.0 + fixed(&body);
                col.push(Box::new(body));
            }
            if h + 8.0 > left {
                break;
            }
            left -= h + 8.0;
            rows.push(Box::new(Rectangle::new().width(nw - 24.0).height(h).radius(14.0).fill(th.frame.c())
                .padding(Padding { top: 10.0, right: 12.0, bottom: 10.0, left: 12.0 })
                .child(Column::new(col).gap(2.0))));
        }
    }
    drop(list);
    let notes = card(th, nw, bot_h).cursor(Pointer)
        .on_click(|_| {
            close();
            crate::apps::open(crate::apps::App::Notifs);
        })
        .child(Column::new(rows).gap(8.0));

    let bottom: Vec<Box<dyn Widget>> = vec![Box::new(cal), Box::new(gap(GAP, 1.0)), sys, Box::new(notes)];
    Rectangle::new().width(w).height(h).padding(Padding { top: 0.0, right: PAD, bottom: 0.0, left: PAD }).child(Column::new(children![
        head,
        gap(1.0, GAP),
        Row::new(bottom).height(bot_h),
    ]).width(inner))
}

// назад / пауза-игра / вперёд — для текущего плеера MPRIS, общей группой кнопок (deco::media_group); big — высота «пуска»
// previous / play-pause / next for the current MPRIS player, as the shared button group (deco::media_group); big is the play
// button's height
pub(crate) fn controls(th: &Theme, hov: &Hover, has: bool, playing: bool, big: f32) -> Row {
    crate::deco::media_group(th, hov, ["dash-prev", "dash-play", "dash-next"], big, playing, has,
        [crate::now::prev, crate::now::toggle, crate::now::next])
}

// дуга-шкала на три четверти круга / a three-quarter-circle gauge arc
pub(crate) fn gauge(th: &Theme, size: f32, v: f32, glyph: &str, color: Color) -> Rectangle {
    let thick = 6.0;
    let rad = (size - thick) / 2.0;
    // у Аманэ 0° — вверх и по часовой; шкала идёт от «7:30» до «4:30» / in Amane 0° is up and clockwise; the gauge runs from "7:30" to "4:30"
    let canvas = Canvas::new().width(size).height(size).shapes(vec![
        Box::new(Arc::new().radius(rad).start(-135.0).sweep(270.0).stroke(thick, th.surface_hi.c()).cap(Cap::Round)),
        Box::new(Arc::new().radius(rad).start(-135.0).sweep(270.0 * v.clamp(0.001, 1.0)).stroke(thick, color).cap(Cap::Round)),
    ]);
    Rectangle::new().width(size).height(size).child(Stack::new(children![
        canvas,
        centered(size, size, icon(glyph, size * 0.26, th.text.c())),
    ]))
}

// календарь: месяц, стрелки и колесо листают / the calendar: a month, arrows and the wheel flip it
fn calendar(th: &Theme, hov: &Hover, shift: i32, w: f32) -> Column {
    const CELL: f32 = 25.0;
    use chrono::{Datelike, NaiveDate};
    let today = chrono::Local::now().date_naive();
    let total = today.year() * 12 + today.month0() as i32 + shift;
    let (y, m0) = (total.div_euclid(12), total.rem_euclid(12) as u32);
    let first = NaiveDate::from_ymd_opt(y, m0 + 1, 1).unwrap_or(today);
    // неделя — с понедельника или с воскресенья (настройки «Регион») / the week starts on Monday or Sunday (the "Region" settings)
    let sunday = crate::theme::setting_str("weekStart", "mon") == "sun";
    let offset = if sunday { first.weekday().num_days_from_sunday() } else { first.weekday().num_days_from_monday() } as i64;
    let months_ru = ["Январь", "Февраль", "Март", "Апрель", "Май", "Июнь", "Июль", "Август", "Сентябрь", "Октябрь", "Ноябрь", "Декабрь"];
    let months_en = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let mname = if crate::l10n::english() { months_en[m0 as usize] } else { months_ru[m0 as usize] };
    let arrow = |id: &'static str, glyph: &str, d: i32| -> Box<dyn Widget> {
        Box::new(Rectangle::new().width(26.0).height(26.0).radius(Full)
            .fill(if hov.is(id) { th.hover() } else { Color::TRANSPARENT })
            .align_child(Center, Center).cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(move |_| Ui::write().cal_shift += d)
            .child(icon(glyph, 11.0, th.text_dim.c())))
    };
    let head = Row::new(vec![
        arrow("cal-prev", "chevron_left", -1),
        Box::new(centered(w - 52.0, 24.0, label(format!("{mname} {y}"), 13.0, th.text.c()).weight(amane::Weight::Bold))),
        arrow("cal-next", "chevron_right", 1),
    ]).width(w).height(26.0).align(Center);
    let cw = w / 7.0;
    let names: [&str; 7] = if crate::l10n::english() { ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] } else { ["пн", "вт", "ср", "чт", "пт", "сб", "вс"] };
    // с воскресенья — вс первым; выходные подсвечены, где бы ни стояли / from Sunday: Su first; weekends highlighted wherever they are
    let order: Vec<usize> = if sunday { vec![6, 0, 1, 2, 3, 4, 5] } else { (0..7).collect() };
    let wd = Row::new(order.iter().map(|&i| -> Box<dyn Widget> {
        Box::new(centered(cw, 20.0, label(names[i].to_string(), 11.0, if i >= 5 { th.accent.c() } else { th.text_dim.c() })))
    }).collect()).width(w);
    let mut rows: Vec<Box<dyn Widget>> = vec![Box::new(head), Box::new(wd)];
    for r in 0..6 {
        let mut cells: Vec<Box<dyn Widget>> = Vec::new();
        for c in 0..7 {
            let d = first + chrono::Duration::days(r * 7 + c - offset);
            let in_month = d.month0() == m0;
            let is_today = d == today;
            let txt = label(d.day().to_string(), 12.0,
                if is_today { th.box3.c() } else if in_month { th.text.c() } else { th.text_dim.a(0.45) });
            let txt = if is_today { txt.weight(amane::Weight::Bold) } else { txt };
            // сегодня — цветок дня третьим акцентом, как на виджете даты и в точках недели (deco.rs): одна мелочь — одно
            // значение везде, а форма у каждого дня своя / today: the day's flower in the third accent, as on the date widget
            // and in the week's dots (deco.rs): one small thing, one meaning everywhere, and each day has its own form
            let shifted = shift != 0;
            let menu_click = move |b: amane::Button| if b == amane::Button::Right { crate::objects::day(d, shifted, pointer_anchor()) };
            let cell: Box<dyn Widget> = if is_today {
                Box::new(Rectangle::new().width(cw).height(CELL).on_click(menu_click).child(Stack::new(children![
                    centered(cw, CELL, Canvas::new().width(26.0).height(26.0)
                        .shapes(crate::deco::form_shapes(crate::deco::today_form(), 13.0, 13.0, 13.0, crate::kit::spin(th), th.accent3.c()))),
                    centered(cw, CELL, txt),
                ])))
            } else {
                Box::new(centered(cw, CELL, txt).on_click(menu_click))
            };
            cells.push(cell);
        }
        rows.push(Box::new(Row::new(cells).width(w).height(CELL)));
    }
    Column::new(rows).width(w).gap(2.0)
}

// ─── погода / the weather ───

fn weather_page(th: &Theme, w: f32, h: f32) -> Rectangle {
    let wx = Weather::read();
    if !wx.ok {
        let msg = format!("{}{}{}", t("погоды пока нет — "),
            if wx.last_error.is_empty() { t("жду ответа от Open-Meteo…").to_string() } else { wx.last_error.clone() },
            t("\nпопробую снова через минуту"));
        return Rectangle::new().width(w).height(h).align_child(Center, Center)
            .child(crate::kit::wrap_label(&msg, 13.0, th.text_dim.c(), 420.0));
    }
    let inner = w - 2.0 * PAD;
    let top_h = 140.0;
    let side_w = 280.0;
    let small_w = (inner - side_w - GAP * 5.0) / 5.0;
    let n = &wx.now;
    let src = match wx.source.as_str() {
        "wifi" => t(" · по Wi-Fi"),
        "ip" => t(" · по IP"),
        "manual" => "",
        _ => t(" · запасной город"),
    };
    // главная карточка — как карточки подключения в менеджерах: акцентная плашка, тёмная печенька со значком погоды,
    // температура крупно (13.11: «чтобы борд не выделялся») / the main card is like the managers' connection cards: an accent
    // plate, a dark cookie with the weather icon, the temperature big (13 Nov: "so the board doesn't stand out")
    let (ink, soft) = (th.on_accent.c(), th.on_accent.a(0.7));
    let cd = 76.0;
    // текст — в ширину карточки за печенькой: длинное описание («преимущественно ясно») переносится, а не вылезает за край
    // the text fits the card's width past the cookie: a long description ("mainly clear") wraps instead of spilling over the edge
    let tw = side_w - 16.0 - 14.0 - cd - 16.0;
    let mut info: Vec<Box<dyn Widget>> = vec![
        Box::new(label(format!("{}°", n.temp), 40.0, ink).weight(amane::Weight::Bold)),
        Box::new(crate::ui::para_b(weather::describe(n.code).to_string(), 13.0, ink, tw, 2)),
        Box::new(Row::new(children![icon("place", 11.0, soft), gap(4.0, 1.0), crate::ui::para(format!("{}{src}", wx.city), 11.0, soft, tw - 15.0, 1)]).align(Center)),
    ];
    if !n.sunrise.is_empty() {
        info.push(Box::new(crate::ui::para(format!("{}{}{}{}", t("восход "), n.sunrise, t(" · закат "), n.sunset), 11.0, soft, tw, 1)));
    }
    let cookie = Rectangle::new().width(cd).height(cd).child(Stack::new(children![
        Canvas::new().width(cd).height(cd).shapes(vec![Box::new(amane::Shape::fill(
            crate::shapes::path(crate::forms::of(crate::forms::Role::BoardHero), cd / 2.0, cd / 2.0, cd / 2.0, crate::kit::spin(th)), ink))]),
        centered(cd, cd, icon(weather::icon_for(n.code, !n.is_day), 34.0, th.accent.c())),
    ]));
    let big = Rectangle::new().width(side_w).height(top_h).radius(amane::Own(22.0)).fill(th.accent.c())
        .padding(Padding { top: 0.0, right: 14.0, bottom: 0.0, left: 16.0 }).align_child(amane::Start, Center).child(Row::new(children![
        cookie,
        gap(16.0, 1.0),
        Column::new(info).gap(2.0),
    ]).align(Center));
    let facts: [(&str, &str, String); 5] = [
        ("thermo", t("ощущается"), format!("{}°", n.feels)),
        ("w_drop", t("влажность"), format!("{}%", n.humidity)),
        ("w_wind", t("ветер"), format!("{:.1}{}", n.wind, weather::wind_unit())),
        ("dashboard", t("давление"), format!("{}{}", n.pressure, t(" мм"))),
        ("w_sunny", t("УФ-индекс"), format!("{:.0}", n.uv)),
    ];
    let mut top: Vec<Box<dyn Widget>> = vec![Box::new(big)];
    for (g, name, val) in facts {
        top.push(Box::new(gap(GAP, 1.0)));
        top.push(Box::new(card(th, small_w, top_h).align_child(Center, Center).child(Column::new(children![
            centered(small_w - 24.0, 24.0, icon(g, 20.0, th.accent.c())),
            centered(small_w - 24.0, 24.0, label(val, 18.0, th.text.c()).weight(amane::Weight::Bold)),
            centered(small_w - 24.0, 16.0, label(name, 11.0, th.text_dim.c())),
        ]).gap(6.0))));
    }
    let bot_h = h - top_h - GAP;
    let hours: Vec<Box<dyn Widget>> = n.hours.iter().map(|hr| -> Box<dyn Widget> {
        Box::new(Column::new(children![
            centered(48.0, 16.0, label(format!("{:02}:00", hr.h), 11.0, th.text_dim.c())),
            centered(48.0, 22.0, icon(weather::icon_for(hr.code, hr.h < 6 || hr.h >= 21), 18.0, th.accent.c())),
            centered(48.0, 18.0, label(format!("{}°", hr.temp), 13.0, th.text.c())),
            centered(48.0, 16.0, label(if hr.pop > 0 { format!("{}%", hr.pop) } else { String::new() }, 11.0, crate::theme::accent2(th))),
        ]).gap(6.0))
    }).collect();
    let hours_card = card(th, inner - side_w - GAP, bot_h).align_child(Center, Center).child(Row::new(hours).gap(6.0));
    let days: Vec<Box<dyn Widget>> = n.days.iter().take(7).enumerate().map(|(i, d)| -> Box<dyn Widget> {
        let name = match i {
            0 => t("сегодня").to_string(),
            1 => t("завтра").to_string(),
            _ => day_name(&d.date),
        };
        Box::new(Row::new(children![
            Rectangle::new().width(70.0).height(20.0).align_child(amane::Start, Center).child(label(name, 12.0, th.text.c())),
            gap(10.0, 1.0),
            icon(weather::icon_for(d.code, false), 13.0, th.accent.c()),
            gap(10.0, 1.0),
            label(format!("{}° / {}°", d.max, d.min), 12.0, th.text.c()),
            gap(10.0, 1.0),
            label(if d.pop > 0 { format!("{}%", d.pop) } else { String::new() }, 11.0, crate::theme::accent2(th)),
        ]).height(20.0).align(Center))
    }).collect();
    let days_card = card(th, side_w, bot_h).child(Column::new(days).gap(3.0));
    Rectangle::new().width(w).height(h).padding(Padding { top: 0.0, right: PAD, bottom: 0.0, left: PAD }).child(Column::new(children![
        Row::new(top).height(top_h),
        gap(1.0, GAP),
        Row::new(children![hours_card, gap(GAP, 1.0), days_card]).height(bot_h),
    ]))
}

// «2026-10-25» → «вс, 25» / "Sun, 25"
fn day_name(date: &str) -> String {
    use chrono::Datelike;
    let Ok(d) = chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d") else { return date.to_string() };
    let i = d.weekday().num_days_from_monday() as usize;
    let wd = if crate::l10n::english() { ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][i] } else { ["пн", "вт", "ср", "чт", "пт", "сб", "вс"][i] };
    format!("{wd}, {}", d.day())
}
