// контекстное меню шелла — одно на всё, по стандарту из docs/dev/SYSTEM.md: заголовок, действия, ползунок или ряд чипов,
// связи, «настроить…», опасное внизу. Детали: заголовок, пункт (значок, галочка, хоткей справа, красный), подменю ▸
// (всплывает сбоку), ряд чипов, ползунок, разделитель. Ширина — по содержимому.
// У каждого пункта своё действие-замыкание: меню не знает, чьё оно (трей, сеть, уведомление…), оно просто вызывает.
// Тут же невидимая «ловушка» во весь экран: клик мимо меню закрывает его
// the shell's context menu: one for everything, per the standard in docs/dev/SYSTEM.md: a header, actions, a slider or a row of chips,
// links, "configure…", dangerous things at the bottom. Parts: a header, an item (icon, checkmark, hotkey on the right, red),
// a submenu ▸ (flies out to the side), a row of chips, a slider, a separator. The width fits the content.
// Every item carries its own action closure: the menu doesn't know whose it is (tray, network, notification…), it just calls.
// Also here: an invisible full-screen "catcher": a click outside the menu closes it

use std::sync::Arc;

use amane::{
    Center, Color, Column, Full, Horizontal, Layer, LayerWindow, Margin, Padding, Parent, Pointer, Rectangle, Row,
    Service, Vertical, Widget, Zone, children,
};

use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, icon, label, text_width};

pub type Act = Arc<dyn Fn() + Send + Sync>;
pub type SetAct = Arc<dyn Fn(u8) + Send + Sync>;

pub fn act(f: impl Fn() + Send + Sync + 'static) -> Act {
    Arc::new(f)
}

#[derive(Clone)]
pub struct Chip {
    pub icon: String,
    pub label: String,
    pub checked: bool,
    pub on: Act,
}

#[derive(Clone)]
pub enum Item {
    Header { title: String, sub: String },
    Action { icon: String, label: String, hint: String, checked: Option<bool>, danger: bool, enabled: bool, on: Act },
    Sub { icon: String, label: String, items: Vec<Item> },
    Row(Vec<Chip>),
    Slider { icon: String, value: u8, on: SetAct },
    Sep,
}

// ─── сборка пунктов / building items ───

pub fn header(title: impl Into<String>, sub: impl Into<String>) -> Item {
    Item::Header { title: title.into(), sub: sub.into() }
}

pub fn item(icon: &str, label: impl Into<String>, f: impl Fn() + Send + Sync + 'static) -> Item {
    Item::Action { icon: icon.to_string(), label: label.into(), hint: String::new(), checked: None, danger: false, enabled: true, on: act(f) }
}

pub fn sub(icon: &str, label: impl Into<String>, items: Vec<Item>) -> Item {
    Item::Sub { icon: icon.to_string(), label: label.into(), items }
}

pub fn chip(icon: &str, label: impl Into<String>, checked: bool, f: impl Fn() + Send + Sync + 'static) -> Chip {
    Chip { icon: icon.to_string(), label: label.into(), checked, on: act(f) }
}

pub fn slider(icon: &str, value: u8, f: impl Fn(u8) + Send + Sync + 'static) -> Item {
    Item::Slider { icon: icon.to_string(), value, on: Arc::new(f) }
}

pub fn sep() -> Item {
    Item::Sep
}

impl Item {
    pub fn hint(mut self, h: impl Into<String>) -> Item {
        // подсказки клавиш выключены в настройках — сочетание не пишем / key hints are off in the settings: no shortcut shown
        if !crate::theme::hints() {
            return self;
        }
        if let Item::Action { hint, .. } = &mut self {
            *hint = h.into();
        }
        self
    }
    pub fn checked(mut self, on: bool) -> Item {
        if let Item::Action { checked, .. } = &mut self {
            *checked = Some(on);
        }
        self
    }
    pub fn danger(mut self) -> Item {
        if let Item::Action { danger, .. } = &mut self {
            *danger = true;
        }
        self
    }
    pub fn enabled(mut self, on: bool) -> Item {
        if let Item::Action { enabled, .. } = &mut self {
            *enabled = on;
        }
        self
    }
}

// где поставить: над панелью по центру значка; у правого края на высоте; от левого нижнего угла (там, где курсор)
// where to place it: above the bar centred on an icon; by the right edge at a height; from the bottom-left corner (where the cursor is)
#[derive(Clone, Copy, Debug)]
pub enum Anchor {
    Bar { right: f32 },
    Right { top: f32, right: f32 },
    BottomLeft { left: f32, bottom: f32, screen_w: f32 },
}

#[derive(Clone)]
pub struct Menu {
    pub items: Vec<Item>,
    pub anchor: Anchor,
}

pub fn open(items: Vec<Item>, anchor: Anchor) {
    INLINE.store(false, std::sync::atomic::Ordering::Relaxed);
    show(Some(Menu { items, anchor }));
}

// меню внутри чужого окна на слое Overlay (редактор стола): своё окно меню композитор кладёт под него, так что его рисует
// само окно-хозяин через inline_view() / a menu inside another Overlay window (the desk editor): the compositor puts the
// menu's own window under it, so the host window draws it itself via inline_view()
static INLINE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn open_inline(items: Vec<Item>, anchor: Anchor) {
    show(Some(Menu { items, anchor }));
    INLINE.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn inline_view(sw: f32, sh: f32) -> Option<Box<dyn Widget>> {
    if !INLINE.load(std::sync::atomic::Ordering::Relaxed) {
        return None;
    }
    let th = Theme::read();
    let ui = Ui::read();
    let hov = Hover::read();
    let menu = ui.menu.clone()?;
    let k = ui.menu_k.value();
    let (w, h) = (width_of(&menu.items), height_of(&menu.items));
    let p = place(menu.anchor, w, h, th.bar_h);
    let x = if p.from_right { sw - p.x - w } else { p.x };
    let y = if p.from_bottom { sh - p.y - h } else { p.y };
    let rows = rows(&th, &hov, &menu.items, "menu", false, w - 2.0 * PADDING);
    let (ox, oy) = origin(menu.anchor, &p);
    let catcher = Rectangle::new().width(sw).height(sh).on_click(|_| dismiss(false));
    let card = Rectangle::new().width(w).height(h).translate(x.round(), y.round()).child(frame(&th, k, rows, ox, oy));
    Some(Box::new(amane::Stack::new(vec![Box::new(catcher), Box::new(card)])))
}

// ─── закрытие из панелей над «ловушкой» / closing from panels above the catcher ───
// Борд, окошки панели, меню приложений и прочие окна слоя Overlay лежат выше невидимой ловушки, поэтому клик по ним
// меню не закрывал. Теперь каждое такое окно на любом нажатии зовёт dismiss(): меню (и быстрая панелька) закрываются, а
// если тот же клик тут же открывает то же самое меню — это повторный ПКМ по тому же месту, и меню остаётся закрытым.
// The dashboard, bar popups, the app menu and other Overlay windows sit above the invisible catcher, so a click on them
// didn't close the menu. Now each such window calls dismiss() on any press: the menu (and the quick panel) close, and if
// the same click goes on to open the very same menu, that's a second right click on the same spot and the menu stays shut.
static JUST_CLOSED: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);

// «то же самое меню»: заголовок и первые пункты / "the same menu": the header and the first items
fn identity(items: &[Item]) -> String {
    let mut s = items.len().to_string();
    for it in items.iter().take(3) {
        match it {
            Item::Header { title, sub } => {
                s.push_str(title);
                s.push_str(sub);
            }
            Item::Action { label, .. } | Item::Sub { label, .. } => s.push_str(label),
            _ => {}
        }
    }
    s
}

pub fn dismiss(keep_quick: bool) {
    let mut ui = Ui::write();
    // память «только что закрыто» живёт до следующего нажатия: нажатие мимо меню её стирает, так что тормоза и пачки
    // событий не путают повторный ПКМ с новым / the "just closed" memory lives until the next press: a press with no menu
    // open wipes it, so lag and bursts of events don't mistake a new right click for a repeat
    let closed = ui.menu.take();
    *JUST_CLOSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        closed.as_ref().map(|m| (identity(&m.items), std::time::Instant::now()));
    if closed.is_some() {
        ui.menu_sub = None;
        crate::motion::go(&mut ui.menu_k, 0.0);
    }
    let quick = if keep_quick { None } else { Some(ui.quick.map(|(k, _, _)| k)) };
    drop(ui);
    match quick {
        Some(Some(k)) => crate::quick::dismissed(k),
        Some(None) => crate::quick::forget(),
        None => {}
    }
}

// Esc в панели: сначала закрыть открытое над ней меню или быструю панельку, и только потом — саму панель
// Esc in a panel: first close a menu or a quick panel open over it, and only then the panel itself
pub fn esc_first() -> bool {
    let (menu, quick) = { let u = Ui::read(); (u.menu.is_some(), u.quick.is_some()) };
    if menu {
        close();
    } else if quick {
        crate::quick::close();
    }
    menu || quick
}

// fn, а не замыкание: её отдают в поток трея / a fn, not a closure: it's handed to the tray thread
pub fn show(menu: Option<Menu>) {
    // нажатие только что закрыло это же меню — значит, это повторный ПКМ по тому же месту / a press just closed this very
    // menu, so this is a second right click on the same spot
    if let Some(m) = &menu {
        let mut jc = JUST_CLOSED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some((id, at)) = jc.take() {
            if at.elapsed() < std::time::Duration::from_secs(3) && id == identity(&m.items) {
                return;
            }
        }
    }
    let mut ui = Ui::write();
    // меню из окошка панели (центр уведомлений, менеджеры) окошко не закрывает
    // a menu from a bar popup (the notification centre, managers) keeps the popup
    let keep = menu.as_ref().map(|m| matches!(m.anchor, Anchor::BottomLeft { .. })).unwrap_or(false);
    if !keep {
        ui.close_all();
    }
    ui.menu_sub = None;
    // другое меню по ПКМ убирает быструю панельку / another right-click menu removes the quick panel
    ui.quick = None;
    crate::motion::go(&mut ui.quick_k, 0.0);
    if let Some(m) = menu {
        if !m.items.is_empty() {
            ui.menu = Some(m);
            crate::motion::go(&mut ui.menu_k, 1.0);
        }
    }
}

pub fn close() {
    let mut ui = Ui::write();
    ui.menu = None;
    ui.menu_sub = None;
    crate::motion::go(&mut ui.menu_k, 0.0);
}

// ─── размеры / sizes ───

const MIN_W: f32 = 220.0;
const MAX_W: f32 = 420.0;
const ITEM_H: f32 = 38.0;
const HEAD_H: f32 = 46.0;
const SEP_H: f32 = 9.0;
const ROW_H: f32 = 44.0;
const SLIDER_H: f32 = 40.0;
const PADDING: f32 = 6.0;
// значок пункта и его место (неко, 15.11: «нет визуальных образов» — значки были 12 px, у половины пунктов их не было вовсе)
// an item's icon and its slot (neko, 15 Nov: "there are no visual images": icons were 12 px, half the items had none)
const ICON: f32 = 17.0;
const LEAD: f32 = 24.0;
// тонкий разделитель между соседними пунктами / the thin divider between neighbouring items
const DIV_H: f32 = 1.0;

// разделять ли пункты линиями (настройка «Разделители в меню») / whether items are divided by lines ("Dividers in menus")
fn dividers() -> bool {
    Theme::read().b("menuDividers", true)
}

// пункт, под которым ставится разделитель, если следом тоже пункт / an item that gets a divider below when an item follows
fn divides(i: &Item) -> bool {
    matches!(i, Item::Action { .. } | Item::Sub { .. } | Item::Slider { .. } | Item::Row(_))
}

fn divider_after(items: &[Item], n: usize) -> bool {
    n + 1 < items.len() && divides(&items[n]) && divides(&items[n + 1]) && dividers()
}

// высота пункта в меню ширины w (внутренней): заголовок и подписи переносятся, длинный пункт — в две строки
// an item's height in a menu of (inner) width w: the header and labels wrap, a long item takes two lines
fn item_h(i: &Item, w: f32) -> f32 {
    match i {
        Item::Header { title, sub } => {
            let tw = w - 24.0;
            let mut h = 10.0 + crate::ui::para_h(title, 13.0, tw, 2);
            if !sub.is_empty() {
                h += 2.0 + crate::ui::para_h(sub, 11.0, tw, 3);
            }
            h.max(HEAD_H)
        }
        Item::Action { label, hint, .. } => {
            let hint_w = if hint.is_empty() { 0.0 } else { text_width(hint, 11.0) + 12.0 };
            (crate::ui::para_h(label, 13.0, action_label_w(w, hint_w), 2) + 16.0).max(ITEM_H)
        }
        Item::Sub { label, .. } => (crate::ui::para_h(label, 13.0, sub_label_w(w), 2) + 16.0).max(ITEM_H),
        Item::Row(_) => ROW_H,
        Item::Slider { .. } => SLIDER_H,
        Item::Sep => SEP_H,
    }
}

fn chip_w(c: &Chip) -> f32 {
    if c.label.is_empty() { 36.0 } else { text_width(&c.label, 11.0) + 44.0 }
}

// ширина по самому длинному пункту / the width of the longest item
fn width_of(items: &[Item]) -> f32 {
    let mut w: f32 = MIN_W;
    for i in items {
        let need = match i {
            Item::Header { title, sub } => text_width(title, 13.0).max(text_width(sub, 11.0)) + 28.0,
            Item::Action { label, hint, .. } => {
                LEAD + 10.0 + 12.0 + 10.0 + text_width(label, 13.0) + if hint.is_empty() { 0.0 } else { text_width(hint, 11.0) + 20.0 } + 28.0 + 22.0
            }
            Item::Sub { label, .. } => LEAD + 10.0 + 12.0 + 10.0 + text_width(label, 13.0) + 40.0,
            Item::Row(chips) => chips.iter().map(chip_w).sum::<f32>() + 6.0 * chips.len().saturating_sub(1) as f32 + 24.0,
            _ => 0.0,
        };
        w = w.max(need);
    }
    w.min(MAX_W) + 2.0 * PADDING
}

// место подписи: минус значок, отступы и место под галочку справа / the label's room: minus the icon, the paddings and the
// checkmark's slot on the right
fn action_label_w(inner_w: f32, hint_w: f32) -> f32 {
    (inner_w - 20.0 - LEAD - 10.0 - 22.0 - hint_w).max(40.0)
}

fn sub_label_w(inner_w: f32) -> f32 {
    (inner_w - 20.0 - LEAD - 10.0 - 18.0).max(40.0)
}

fn height_of(items: &[Item]) -> f32 {
    let w = width_of(items) - 2.0 * PADDING;
    let lines = (0..items.len()).filter(|&n| divider_after(items, n)).count() as f32;
    items.iter().map(|i| item_h(i, w)).sum::<f32>() + lines * DIV_H + 2.0 * PADDING
}

// ─── отрисовка / drawing ───

fn rows(th: &Theme, hov: &Hover, items: &[Item], prefix: &str, in_flyout: bool, inner_w: f32) -> Vec<Box<dyn Widget>> {
    let mut out: Vec<Box<dyn Widget>> = Vec::new();
    let mut y = PADDING;
    for (n, it) in items.iter().enumerate() {
        let hid = format!("{prefix}-{n}");
        let h = item_h(it, inner_w);
        match it {
            Item::Header { title, sub } => {
                let mut col: Vec<Box<dyn Widget>> = vec![Box::new(crate::ui::para_b(title.clone(), 13.0, th.text.c(), inner_w - 24.0, 2))];
                if !sub.is_empty() {
                    col.push(Box::new(crate::ui::para(sub.clone(), 11.0, th.text_dim.c(), inner_w - 24.0, 3)));
                }
                out.push(Box::new(Rectangle::new().width(Parent).height(h)
                    .padding(Padding { top: 6.0, right: 12.0, bottom: 4.0, left: 12.0 })
                    .child(Column::new(col).width(Parent).gap(2.0))));
            }
            Item::Sep => {
                out.push(Box::new(Rectangle::new().width(Parent).height(h).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
                    .align_child(Center, Center).child(Rectangle::new().width(Parent).height(1.0).fill(th.line.c()))));
            }
            Item::Action { icon: glyph, label: text, hint, checked, danger, enabled, on } => {
                let color = if !*enabled { th.text_dim.a(0.6) } else if *danger { th.danger.c() } else { th.text.c() };
                // галочка или значок в одном и том же месте — подписи стоят ровно
                // a checkmark or an icon in the same slot, so the labels line up
                // значок пункта; нет своего — на его месте галочка выбора / the item's icon; without one the checkmark takes its place
                let tint = if !*enabled { th.text_dim.a(0.6) } else if *danger { th.danger.c() } else { th.accent.c() };
                let lead = Rectangle::new().width(LEAD).height(ITEM_H).align_child(Center, Center);
                let lead = if !glyph.is_empty() {
                    lead.child(icon(glyph, ICON, tint))
                } else if *checked == Some(true) {
                    lead.child(icon("check", ICON - 2.0, th.accent.c()))
                } else {
                    lead
                };
                // со значком галочка уходит направо / with an icon the checkmark moves to the right
                let trail_check = !glyph.is_empty() && *checked == Some(true);
                // подпись — в своей ширине, хоткей — справа (два «растяжимых» куска делили бы место пополам)
                // the label gets its own width, the hotkey goes on the right (two "stretchy" pieces would split the room in half)
                let hint_w = if hint.is_empty() { 0.0 } else { text_width(hint, 11.0) + 12.0 };
                let label_w = action_label_w(inner_w, hint_w);
                let mut row: Vec<Box<dyn Widget>> = vec![Box::new(lead), Box::new(gap(10.0, 1.0)),
                    Box::new(Rectangle::new().width(label_w).height(h).align_child(amane::Start, Center)
                        .child(crate::ui::para(text.clone(), 13.0, color, label_w, 2)))];
                if !hint.is_empty() {
                    row.push(Box::new(Rectangle::new().width(hint_w).height(ITEM_H).align_child(amane::End, Center)
                        .child(label(hint.clone(), 11.0, th.text_dim.a(0.8)))));
                }
                let trail = Rectangle::new().width(22.0).height(ITEM_H).align_child(amane::End, Center);
                row.push(Box::new(if trail_check { trail.child(icon("check", 13.0, th.accent.c())) } else { trail }));
                let (en, on2, hid2) = (*enabled, on.clone(), hid.clone());
                let flyout = in_flyout;
                out.push(Box::new(Rectangle::new().width(Parent).height(h).radius(12.0)
                    .fill(if hov.is(&hid) && en { th.hover() } else { Color::TRANSPARENT })
                    .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 8.0 })
                    .align_child(amane::Start, Center)
                    .cursor(if en { Pointer } else { amane::NotAllowed })
                    .on_hover(move |inside| {
                        Hover::set(&hid2, inside);
                        // навели на обычный пункт главного меню — подменю закрыть / hovering a plain main-menu item closes the submenu
                        if inside && !flyout {
                            let mut ui = Ui::write();
                            if ui.menu_sub.is_some() {
                                ui.menu_sub = None;
                            }
                        }
                    })
                    .on_click(move |_| {
                        if en {
                            close();
                            on2();
                        }
                    })
                    .child(Row::new(row).width(Parent).align(Center))));
            }
            Item::Sub { icon: glyph, label: text, .. } => {
                let open = hov.is(&hid);
                let (hid2, idx, iy) = (hid.clone(), n, y);
                let lead = Rectangle::new().width(LEAD).height(ITEM_H).align_child(Center, Center);
                let lead = if glyph.is_empty() { lead } else { lead.child(icon(glyph, ICON, th.accent.c())) };
                let row = Row::new(children![
                    lead,
                    gap(10.0, 1.0),
                    Rectangle::new().width(sub_label_w(inner_w)).height(h).align_child(amane::Start, Center)
                        .child(crate::ui::para(text.clone(), 13.0, th.text.c(), sub_label_w(inner_w), 2)),
                    Rectangle::new().width(18.0).height(ITEM_H).align_child(amane::End, Center)
                        .child(icon("chevron_right", 10.0, th.text_dim.c())),
                ]).width(Parent).align(Center);
                out.push(Box::new(Rectangle::new().width(Parent).height(h).radius(12.0)
                    .fill(if open { th.hover() } else { Color::TRANSPARENT })
                    .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 8.0 })
                    .align_child(amane::Start, Center).cursor(Pointer)
                    .on_hover(move |inside| {
                        Hover::set(&hid2, inside);
                        if inside {
                            Ui::write().menu_sub = Some((idx, iy));
                        }
                    })
                    .on_click(move |_| Ui::write().menu_sub = Some((idx, iy)))
                    .child(row)));
            }
            Item::Row(chips) => {
                let mut cs: Vec<Box<dyn Widget>> = Vec::new();
                for (ci, c) in chips.iter().enumerate() {
                    let cid = format!("{hid}-{ci}");
                    let cid2 = cid.clone();
                    let on = c.on.clone();
                    let (bg, fg) = if c.checked {
                        (th.accent.c(), th.on_accent.c())
                    } else if hov.is(&cid) {
                        (th.tonal_hi(), th.accent.c())
                    } else {
                        (th.tonal(), th.accent.c())
                    };
                    let inner: Box<dyn Widget> = if c.label.is_empty() {
                        Box::new(icon(&c.icon, 12.0, fg))
                    } else if c.icon.is_empty() {
                        Box::new(label(c.label.clone(), 11.0, fg))
                    } else {
                        Box::new(Row::new(children![icon(&c.icon, 11.0, fg), label(c.label.clone(), 11.0, fg)]).gap(6.0).align(Center))
                    };
                    cs.push(Box::new(Rectangle::new().width(chip_w(c)).height(32.0).radius(Full).fill(bg)
                        .align_child(Center, Center).cursor(Pointer)
                        .on_hover(move |inside| Hover::set(&cid2, inside))
                        .on_click(move |_| {
                            close();
                            on();
                        })
                        .child(Row::new(vec![inner]).align(Center))));
                }
                out.push(Box::new(Rectangle::new().width(Parent).height(h).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
                    .align_child(amane::Start, Center).child(Row::new(cs).gap(6.0).align(Center))));
            }
            Item::Slider { icon: glyph, value, on } => {
                let sw = inner_w - 16.0;
                let set = { let on = on.clone(); move |v: u8| on(v) };
                out.push(Box::new(Rectangle::new().width(Parent).height(h).padding(Padding { top: 4.0, right: 8.0, bottom: 4.0, left: 8.0 })
                    .child(menu_slider(th, *value as f32 / 100.0, glyph, sw, set))));
            }
        }
        y += h;
        // тонкая линия между пунктами — от значка до края, скруглённая / a thin line between items, from the icon to the edge,
        // rounded
        if divider_after(items, n) {
            out.push(Box::new(Rectangle::new().width(Parent).height(DIV_H)
                .padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 })
                .child(Rectangle::new().width(Parent).height(DIV_H).radius(Full).fill(th.line.a(0.55)))));
            y += DIV_H;
        }
    }
    out
}

// ползунок для меню: потоньше большого, тянется и крутится, меню не закрывает
// a slider for menus: slimmer than the big one, drags and scrolls, doesn't close the menu
fn menu_slider(th: &Theme, v: f32, glyph: &str, w: f32, set: impl Fn(u8) + Clone + Send + Sync + 'static) -> Rectangle {
    crate::parts::m3e_slider(th, "menu-slider", glyph, v, w, 32.0, false, set, None)
}

// меню раскрывается из точки, откуда его вызвали (ox, oy — доли размера), пункты приходят по очереди
// the menu unfolds from the point it was called from (ox, oy are fractions of the size), the items arrive one after another
fn frame(th: &Theme, k: f32, rows: Vec<Box<dyn Widget>>, ox: f32, oy: f32) -> Rectangle {
    let rise = if oy > 0.5 { 6.0 } else { -6.0 };
    crate::motion::unfold(Rectangle::new()
        .width(Parent)
        .height(Parent)
        .radius(18.0)
        .fill(th.frame.c())
        .border(1.0, th.line.c())
        .padding(PADDING)
        .child(Column::new(crate::motion::stagger(rows, k, rise))), k, ox, oy)
}

// откуда раскрывается меню: от панели — снизу по центру, у курсора — с его угла, справа — с правого верхнего
// where the menu unfolds from: from the bar, the bottom middle; at the cursor, its corner; on the right, the top right
fn origin(anchor: Anchor, p: &Place) -> (f32, f32) {
    match anchor {
        Anchor::Bar { .. } => (0.5, 1.0),
        Anchor::Right { .. } => (1.0, 0.0),
        Anchor::BottomLeft { left, .. } => (if p.x + 1.0 < left { 1.0 } else { 0.0 }, 0.0),
    }
}

// где стоит окно меню (отступы от краёв экрана) / where the menu window sits (margins from the screen edges)
struct Place {
    from_right: bool,
    x: f32,          // отступ от правого или левого края / the margin from the right or the left edge
    from_bottom: bool,
    y: f32,          // отступ от низа или верха / the margin from the bottom or the top
}

fn place(anchor: Anchor, w: f32, h: f32, bar_h: f32) -> Place {
    match anchor {
        Anchor::Bar { right } => {
            // не вылезать за левый край у кнопок слева (точки страниц, панель задач) / don't go past the left edge for buttons on the left
            let sw = crate::ui::screen().0;
            Place { from_right: true, x: (right - w / 2.0).min(sw - w - 8.0).max(8.0), from_bottom: true, y: bar_h + 6.0 }
        }
        Anchor::Right { top, right } => Place { from_right: true, x: right, from_bottom: false, y: top },
        Anchor::BottomLeft { left, bottom, screen_w } => {
            let x = if left + w > screen_w - 8.0 { (left - w).max(8.0) } else { left };
            Place { from_right: false, x, from_bottom: true, y: (bottom - h).max(bar_h + 6.0) }
        }
    }
}

fn window(ns: &'static str, w: f32, h: f32, p: &Place) -> LayerWindow {
    let mut m = Margin { top: 0, right: 0, bottom: 0, left: 0 };
    if p.from_right { m.right = p.x as i32 } else { m.left = p.x as i32 }
    if p.from_bottom { m.bottom = p.y as i32 } else { m.top = p.y as i32 }
    LayerWindow::new()
        .width(w)
        .height(h)
        .anchor_horizontal(if p.from_right { Horizontal::Right } else { Horizontal::Left })
        .anchor_vertical(if p.from_bottom { Vertical::Bottom } else { Vertical::Top })
        .margin(m)
        .layer(Layer::Overlay)
        // отступы — от края экрана, а не от места, что осталось после панели и рамки
        // margins count from the screen edge, not from the room left after the bar and the frame
        .space(Zone::Ignore)
        .namespace(ns)
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let ui = Ui::read();
    let hov = Hover::read();
    let k = ui.menu_k.value();
    let Some(menu) = ui.menu.clone().filter(|_| !INLINE.load(std::sync::atomic::Ordering::Relaxed)) else {
        crate::popup::lowered("prismshell-menu");
        return crate::popup::idle("prismshell-menu");
    };
    let w = width_of(&menu.items);
    let h = height_of(&menu.items);
    let p = place(menu.anchor, w, h, th.bar_h);
    let rows = rows(&th, &hov, &menu.items, "menu", false, w - 2.0 * PADDING);
    let (ox, oy) = origin(menu.anchor, &p);
    crate::popup::raise("prismshell-menu", window("prismshell-menu", w, h, &p).child(frame(&th, k, rows, ox, oy)))
}

// подменю: сбоку от своего пункта, в сторону, где есть место / the submenu: beside its item, towards where there's room
pub fn flyout() -> LayerWindow {
    let th = Theme::read();
    let ui = Ui::read();
    let hov = Hover::read();
    let (Some(menu), Some((idx, iy))) = (ui.menu.clone(), ui.menu_sub) else {
        crate::popup::lowered("prismshell-submenu");
        return crate::popup::idle("prismshell-submenu");
    };
    let Some(Item::Sub { items, .. }) = menu.items.get(idx) else {
        return crate::popup::idle("prismshell-submenu");
    };
    let (w, h) = (width_of(&menu.items), height_of(&menu.items));
    let (fw, fh) = (width_of(items), height_of(items));
    let p = place(menu.anchor, w, h, th.bar_h);
    // меню прижато справа — подменю открывается влево, иначе вправо / a menu pinned to the right opens its submenu leftwards, else rightwards
    let sw = crate::ui::screen().0;
    // в «свою» сторону, а если там нет места — в другую / towards "its" side, or the other one if there's no room
    let room_far = sw - p.x - w; // место за дальним от якоря краем меню / room past the menu's edge away from the anchor
    // меню у курсора, отражённое влево (не влезло справа), — и подменю тоже влево, если есть место
    // a menu at the cursor that was flipped left (didn't fit on the right): the submenu goes left too, if there's room
    let flipped = matches!(menu.anchor, Anchor::BottomLeft { left, .. } if p.x + w <= left + 1.0) && p.x >= fw;
    let (from_right, fx) = if room_far >= fw && !flipped { (p.from_right, p.x + w - 6.0) } else { (p.from_right, (p.x - fw + 6.0).max(4.0)) };
    let fy = if p.from_bottom { (p.y + h - iy - fh + PADDING).max(th.bar_h + 6.0) } else { p.y + iy - PADDING };
    let fp = Place { from_right, x: fx, from_bottom: p.from_bottom, y: fy };
    let rows = rows(&th, &hov, items, "submenu", true, fw - 2.0 * PADDING);
    // подменю — со стороны своего пункта / the submenu, from the side of its item
    let ox = if fx < p.x { 1.0 } else { 0.0 };
    crate::popup::raise("prismshell-submenu", window("prismshell-submenu", fw, fh, &fp).child(frame(&th, ui.menu_k.value(), rows, ox, 0.0)))
}

// невидимая ловушка: пока открыто меню или окошко панели, клик в любом месте закрывает его
// an invisible catcher: while a menu or a bar popup is open, a click anywhere closes it
pub fn catcher() -> LayerWindow {
    let ui = Ui::read();
    if ui.menu.is_none() && ui.quick.is_none() && ui.pop.is_none() && !ui.launcher && !ui.monitor {
        return crate::popup::idle("prismshell-catcher");
    }
    // окошко панели открыто — ловушка не накрывает саму панель: клик по другой кнопке панели сразу открывает её окошко, а не
    // только закрывает текущее (неко, 15.12) / a bar popup is open: the catcher leaves the bar itself uncovered, so a click on
    // another bar button opens its popup at once instead of only closing the current one (neko, 15 Dec)
    let keep_bar = ui.pop.is_some() && ui.menu.is_none() && ui.quick.is_none();
    let bar_h = if keep_bar { crate::theme::Theme::read().bar_h as i32 } else { 0 };
    LayerWindow::new()
        .width(Full)
        .height(Full)
        .margin(amane::Margin { top: 0, right: 0, bottom: bar_h, left: 0 })
        .layer(Layer::Top)
        .space(Zone::Ignore)
        .namespace("prismshell-catcher")
        .child(Rectangle::new().width(Parent).height(Parent).on_click(|_| {
            // сначала меню, потом окошко панели / the menu first, then the bar popup
            let (menu, quick, pop, mon) = { let u = Ui::read(); (u.menu.is_some(), u.quick.is_some(), u.pop.is_some(), u.monitor) };
            if menu { close() } else if quick { crate::quick::close() } else if pop { crate::barpop::close() } else if mon { crate::sysmon::close() } else { crate::launcher::close() }
        }))
}
