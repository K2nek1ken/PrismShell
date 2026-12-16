// всплывающие уведомления — «ящик» в правом верхнем углу рамки (стыкуется и с верхом, и с правым краем), как в старом шелле.
// Сервер уведомлений — Аманэ (org.freedesktop.Notifications); тут — что всплывает и на сколько:
// карточка висит 6 с (пока курсор над ящиком — время стоит), срочные — пока не закроешь, разом не больше 4.
// Ушедшая по времени карточка остаётся в истории (она для центра уведомлений — следующий шаг).
// Клик — действие по умолчанию (или убрать), крестик / СКМ — убрать, ПКМ — меню: действия, «убрать», «не показывать от …»
// notification popups: a "drawer" in the top-right corner of the frame (joins both the top and the right edge), as in the old shell.
// The notification server is Amane (org.freedesktop.Notifications); here is what pops up and for how long:
// a card stays 6 s (the clock stops while the cursor is over the drawer), urgent ones until closed, at most 4 at once.
// A card that timed out stays in the history (that's for the notification centre, the next step).
// Click runs the default action (or dismisses), the cross / middle click dismisses, right click opens a menu: actions, "dismiss", "don't show from …"

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use amane::{
    Animation, Button, Center, Column, Full, Horizontal, Image, InputArea, Layer, LayerWindow, Margin,
    Notification, Notifications, Padding, Parent, Pointer, Rectangle, Row, ScrollArea, Service, Text, Urgency, Vertical, Widget,
    Zone, children,
};

use crate::l10n::t;
use crate::menu::Anchor;
use crate::state::Hover;
use crate::theme::{Theme, font};
use crate::ui::{Corner, ear, gap, icon, label};

const CW: f32 = 360.0; // ширина карточек / card width
const PAD: f32 = 6.0; // поля вокруг карточек / margins around the cards
const IN: f32 = 12.0; // поля внутри карточки / padding inside a card
const SPACING: f32 = 8.0;
const BIG_R: f32 = 28.0;
// сколько висит уведомление — из настроек (notifTimeout, секунды) / how long a notification stays, from the settings (notifTimeout, seconds)
fn life() -> Duration {
    Duration::from_secs_f64(crate::theme::setting_num("notifTimeout", 6.0).clamp(1.0, 120.0))
}
const MAX_POPUPS: usize = 4;

thread_local! {
    // строка «заглушены» раскрыта / the "muted" row is unfolded
    static SHOW_MUTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    // как далеко выехала каждая карточка / how far each card has slid out
    static ARRIVE: std::cell::RefCell<std::collections::HashMap<u32, amane::Animation>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}
// журнал уведомлений не бесконечный: картинки из уведомлений лежат в XDG_RUNTIME_DIR, то есть в оперативной памяти, и
// болтливый мессенджер за неделю набил бы её тысячами; старше сотни — убираем вместе с картинками
// the notification history isn't endless: pictures from notifications live in XDG_RUNTIME_DIR, that is in RAM, and a chatty
// messenger would fill it with thousands in a week; past a hundred they go, pictures included
const HISTORY: usize = 100;

// как рисовать карточку: во всплывашке и в центре уведомлений она одна и та же, разные ширина, число строк и место меню
// how to draw a card: in a popup and in the notification centre it's the same card, with a different width, line count and menu spot
#[derive(Clone, Copy)]
struct Style {
    width: f32,
    lines: usize,
    menu: MenuAt,
}

#[derive(Clone, Copy)]
enum MenuAt {
    Fixed(Anchor),
    // там, где курсор в центре уведомлений / where the cursor is in the notification centre
    Pointer,
}

const POPUP: Style = Style { width: CW, lines: 4, menu: MenuAt::Fixed(Anchor::Bar { right: 0.0 }) };

struct Popup {
    id: u32,
    left: Duration,
    critical: bool,
}

pub struct NotifUi {
    popups: Vec<Popup>,
    last_id: u32,
    // prismshell: самое свежее «пришло или заменено»: заменённое уведомление (тот же номер) показывается снова
    // the latest "arrived or replaced": a replaced notification (the same id) shows again
    last_time: std::time::SystemTime,
    hovered: bool,
    tick: Instant,
    pub dnd: bool,
    // «не беспокоить» на время: когда снять само / timed DND: when it lifts itself
    dnd_until: Option<Instant>,
    // всё с номером до этого — прочитано (центр открывали) / everything up to this id is read (the centre was opened)
    read_upto: u32,
    // имя значка → файл (поиск по темам значков медленный, поэтому один раз) / icon name → file (theme lookup is slow, so once)
    icons: HashMap<String, Option<String>>,
    pub height: Animation,
}

impl Service for NotifUi {
    fn new() -> Self {
        NotifUi {
            popups: Vec::new(),
            last_id: 0,
            last_time: std::time::SystemTime::UNIX_EPOCH,
            hovered: false,
            tick: Instant::now(),
            dnd: false,
            dnd_until: None,
            read_upto: 0,
            icons: HashMap::new(),
            height: crate::motion::enter(0.0),
        }
    }

    fn interval() -> Duration {
        Duration::from_millis(100)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        if let Some(u) = self.dnd_until {
            if now >= u {
                self.dnd = false;
                self.dnd_until = None;
            }
        }
        let dt = now - self.tick;
        self.tick = now;
        let muted = crate::theme::muted_apps();
        let before: Vec<u32> = self.popups.iter().map(|p| p.id).collect();
        let mut to_dismiss = Vec::new();
        let target;
        {
            let list = Notifications::read();
            let all = list.list();
            // звук — один на пачку, а не на каждое / one sound per batch, not one each
            let mut ring = false;
            let since = self.last_time;
            for n in all.iter().filter(|n| n.id() > self.last_id || (self.last_id > 0 && n.received() > since)) {
                self.last_time = self.last_time.max(n.received());
                // заменённое: та же карточка начинает жить заново / a replaced one: the same card starts its life over
                if let Some(p) = self.popups.iter_mut().find(|p| p.id == n.id()) {
                    p.left = life();
                    continue;
                }
                if muted.iter().any(|a| a == n.app_name()) {
                    to_dismiss.push(n.id());
                    continue;
                }
                let critical = matches!(n.urgency(), Urgency::Critical);
                let center = CENTER_OPEN.load(std::sync::atomic::Ordering::Relaxed);
                if (!self.dnd || critical) && !center {
                    // свои срочные (батарея) не висят вечно: карточка уходит через 15 с, в центре остаётся (неко, 11.12)
                    // our own urgent ones (the battery) don't hang forever: the card leaves after 15 s, it stays in the
                    // centre (neko, 11 Dec)
                    let ours = n.app_name() == "PrismShell";
                    let left = if critical && ours { life().max(Duration::from_secs(15)) } else { life() };
                    self.popups.push(Popup { id: n.id(), left, critical: critical && !ours });
                }
                ring |= !self.dnd || critical;
                let name = n.icon().to_string();
                if !name.is_empty() && n.image().is_empty() && !self.icons.contains_key(&name) {
                    let found = crate::tray::find_icon(&name, "");
                    self.icons.insert(name, found);
                }
            }
            if ring {
                crate::sounds::play("notify");
            }
            if all.len() > HISTORY {
                let mut ids: Vec<u32> = all.iter().map(|n| n.id()).collect();
                ids.sort_unstable();
                for id in ids.into_iter().take(all.len() - HISTORY) {
                    if !self.popups.iter().any(|p| p.id == id) {
                        to_dismiss.push(id);
                    }
                }
            }
            if let Some(max) = all.iter().map(|n| n.id()).max() {
                self.last_id = self.last_id.max(max);
            }
            // пришло, пока центр открыт, — уже на глазах, значит прочитано / arrived while the centre is open: already seen, so read
            if CENTER_OPEN.load(std::sync::atomic::Ordering::Relaxed) {
                self.read_upto = self.last_id;
            }
            // приложение само закрыло уведомление — убираем и карточку / the app closed it itself: the card goes too
            self.popups.retain(|p| all.iter().any(|n| n.id() == p.id));
            if !self.hovered {
                for p in self.popups.iter_mut().filter(|p| !p.critical) {
                    p.left = p.left.saturating_sub(dt);
                }
            }
            self.popups.retain(|p| p.critical || !p.left.is_zero());
            // карточек нет — значит, и курсора над ними нет (ящик мог исчезнуть прямо под ним, не сказав «ушёл»)
            // no cards means no cursor over them either (the drawer may have vanished right under it without saying "left")
            if self.popups.is_empty() {
                self.hovered = false;
            }
            while self.popups.len() > MAX_POPUPS {
                self.popups.remove(0);
            }
            let heights: Vec<f32> = self.popups.iter()
                .filter_map(|p| all.iter().find(|n| n.id() == p.id))
                .map(|n| card_height(n, POPUP))
                .collect();
            target = if heights.is_empty() {
                0.0
            } else {
                heights.iter().sum::<f32>() + SPACING * (heights.len() - 1) as f32 + PAD * 2.0
            };
        }
        for id in to_dismiss {
            Notifications::dismiss(id);
        }
        crate::motion::follow(&mut self.height, target);
        let after: Vec<u32> = self.popups.iter().map(|p| p.id).collect();
        before != after
    }
}

// «не показывать от …»: в общий список настроек (тот же, что у старого шелла) и убрать уже пришедшие
// "don't show from …": into the shared settings list (the same as the old shell's) and remove the ones already here
thread_local! {
    // когда центр впервые увидел уведомление — для въезда новых / when the centre first saw a notification, for new ones coming in
    static SEEN: std::cell::RefCell<std::collections::HashMap<u32, std::time::Instant>> = std::cell::RefCell::new(std::collections::HashMap::new());
    // прошлая наибольшая прокрутка; -1 — ещё не рисовали / the last biggest scroll; -1 means not drawn yet
    static PREV_MAX: std::cell::Cell<f32> = const { std::cell::Cell::new(-1.0) };
}

pub fn mute(app: &str) {
    let mut list = crate::theme::muted_apps();
    if !list.iter().any(|a| a == app) {
        list.push(app.to_string());
    }
    crate::theme::set_setting("mutedApps", serde_json::json!(list));
    let ids: Vec<u32> = Notifications::read().list().iter().filter(|n| n.app_name() == app).map(|n| n.id()).collect();
    for id in ids {
        Notifications::dismiss(id);
    }
}

// разметку (<b>, <a href> …) показываем просто текстом / markup (<b>, <a href> …) is shown as plain text
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut tag = false;
    for ch in s.chars() {
        match ch {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")
        .replace("&#39;", "'").replace("&amp;", "&").trim().to_string()
}

fn body_text(n: &Notification, st: Style) -> Text {
    Text::new(plain(n.body())).font(font()).size(crate::ui::fs(12.0)).weight(crate::theme::base_weight()).wrap().max_lines(st.lines)
}

// высота шапки: строка приложения и заголовок до двух строк, не ниже картинки
// the header's height: the app line and a title up to two lines, no lower than the picture
fn head_height(n: &Notification, st: Style) -> f32 {
    let tw = st.width - IN * 2.0 - 34.0 - 8.0 - 24.0;
    (15.0 + 2.0 + crate::ui::para_h(&plain(n.summary()), 13.0, tw, 2)).max(34.0)
}

fn card_height(n: &Notification, st: Style) -> f32 {
    let mut h = IN * 2.0 + head_height(n, st);
    if !plain(n.body()).is_empty() {
        h += 6.0 + body_text(n, st).height_in(st.width - IN * 2.0);
    }
    if !n.actions().is_empty() {
        h += 6.0 + 28.0;
    }
    h
}

fn ago(when: SystemTime) -> String {
    let m = SystemTime::now().duration_since(when).map(|d| d.as_secs() / 60).unwrap_or(0);
    if m < 1 {
        t("сейчас").to_string()
    } else if m < 60 {
        format!("{m}{}", t(" мин назад"))
    } else {
        format!("{}{}", m / 60, t(" ч назад"))
    }
}

fn open_menu(n: &Notification, anchor: Anchor) {
    crate::objects::notification(n, anchor);
}

fn card(th: &Theme, hov: &Hover, ui: &NotifUi, n: &Notification, st: Style, corners: Option<(f32, f32)>) -> Rectangle {
    let id = n.id();
    let critical = matches!(n.urgency(), Urgency::Critical);

    // картинка уведомления, иначе значок приложения, иначе «i» / the notification's picture, else the app icon, else an "i"
    let pic = Rectangle::new().width(34.0).height(34.0).radius(12.0).clip();
    let icon_file = ui.icons.get(n.icon()).cloned().flatten();
    let pic = if !n.image().is_empty() {
        pic.fill(crate::ui::small_cover(n.image().to_string(), 34.0, 34.0))
    } else if let Some(shaped) = (icon_file.is_some() || !n.app_name().is_empty()).then_some(())
        .and_then(|_| crate::iconshape::shaped(th, 34.0, |s| {
            // с формой значков — значок программы на её подложке, как в меню приложений / with icon shapes, the app icon on
            // their backing, as in the app menu
            let r = Rectangle::new().width(s).height(s);
            match &icon_file {
                Some(f) => r.fill(Image::contain(f.clone())),
                None => r.child(crate::floppy::floppy(n.app_name(), s)),
            }
        })) {
        shaped
    } else if let Some(f) = icon_file {
        pic.fill(th.tonal()).align_child(Center, Center)
            .child(Rectangle::new().width(22.0).height(22.0).fill(Image::contain(f)))
    } else if !n.app_name().is_empty() {
        // у программы нет значка — дискета с её названием / the program has no icon: a floppy with its name
        pic.align_child(Center, Center).child(crate::floppy::floppy(n.app_name(), 30.0))
    } else {
        pic.fill(th.tonal()).align_child(Center, Center).child(icon("info", 16.0, th.accent.c()))
    };

    let app = if n.app_name().is_empty() { t("приложение").to_string() } else { n.app_name().to_string() };
    // заголовок — до двух строк, шапка растёт под него / the title up to two lines, the header grows to fit it
    let tw = st.width - IN * 2.0 - 34.0 - 8.0 - 24.0;
    let ago_s = format!(" · {}", ago(n.received()));
    let app_w = (tw - crate::ui::text_width(&ago_s, 11.0)).max(40.0);
    let summary = crate::ui::para_b(plain(n.summary()), 13.0, th.text.c(), tw, 2);
    let head_h = head_height(n, st);
    let titles = Column::new(children![
        Row::new(children![
            crate::ui::para(app.clone(), 11.0, th.accent.c(), app_w.min(crate::ui::text_width(&app, 11.0) + 1.0), 1),
            label(ago_s, 11.0, th.text_dim.c()),
        ]),
        summary,
    ])
    .width(tw)
    .gap(2.0);

    let close_id = format!("notif-x-{id}");
    let cid = close_id.clone();
    let close = Rectangle::new()
        .width(24.0)
        .height(24.0)
        .radius(Full)
        .fill(if hov.is(&close_id) { th.hover() } else { amane::Color::TRANSPARENT })
        .align_child(Center, Center)
        .cursor(Pointer)
        .on_hover(move |inside| Hover::set(&cid, inside))
        .on_click(move |_| Notifications::dismiss(id))
        .child(icon("close", 11.0, th.text_dim.c()));

    let mut col: Vec<Box<dyn Widget>> = vec![Box::new(
        Row::new(children![pic, gap(8.0, 1.0), titles, close]).width(Parent).height(head_h).align(Center),
    )];
    if !plain(n.body()).is_empty() {
        col.push(Box::new(gap(1.0, 6.0)));
        // текст с переносом сам займёт всю высоту, что ему дадут, — даём ровно сколько нужно
        // wrapped text takes all the height it's given, so it gets exactly what it needs
        let bh = body_text(n, st).height_in(st.width - IN * 2.0);
        col.push(Box::new(Rectangle::new().width(Parent).height(bh).child(body_text(n, st).color(th.text_dim.c()))));
    }
    if !n.actions().is_empty() {
        col.push(Box::new(gap(1.0, 6.0)));
        let mut buttons: Vec<Box<dyn Widget>> = Vec::new();
        for (i, a) in n.actions().iter().enumerate() {
            let key = a.key().to_string();
            let hid = format!("notif-a-{id}-{i}");
            let hid2 = hid.clone();
            buttons.push(Box::new(
                Rectangle::new()
                    .width(crate::ui::text_width(a.label(), 11.0) + 22.0)
                    .height(28.0)
                    .radius(Full)
                    .fill(if hov.is(&hid) { th.tonal_hi() } else { th.tonal() })
                    .align_child(Center, Center)
                    .cursor(Pointer)
                    .on_hover(move |inside| Hover::set(&hid2, inside))
                    .on_click(move |_| Notifications::invoke(id, &key))
                    .child(label(a.label().to_string(), 11.0, th.accent.c())),
            ));
        }
        col.push(Box::new(Row::new(buttons).gap(6.0).height(28.0)));
    }

    let n2 = n.clone();
    let base = Rectangle::new().width(st.width).height(card_height(n, st));
    // в центре уведомлений — плитками одной группы, без обводки (неко, 15.12, как M3); всплывашка — отдельной карточкой
    // in the notification centre: tiles of one group without an outline (neko, 15 Dec, as M3); a popup is a card of its own
    let glass = crate::glass::on();
    let surface = if glass { crate::glass::tile(th) } else { th.surface.c() };
    let base = match corners {
        Some(c) => crate::parts::tile(base, c).fill(if critical { th.danger.a(0.16) } else { surface }),
        None => base.radius(20.0).fill(if critical { th.danger.a(0.12) } else { surface })
            .border(1.0, if critical { th.danger.c() } else if glass { th.line.a(0.5) } else { th.line.c() }),
    };
    base
        .padding(IN)
        .cursor(Pointer)
        .on_click(move |b| match b {
            Button::Left => Notifications::click(id),
            Button::Middle => Notifications::dismiss(id),
            _ => open_menu(&n2, match st.menu {
                MenuAt::Fixed(a) => a,
                MenuAt::Pointer => crate::barpop::pointer_anchor(),
            }),
        })
        .child(Column::new(col).width(Parent))
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let hov = Hover::read();
    let ui = NotifUi::read();
    let list = Notifications::read();

    let hh = ui.height.value();
    if hh < 0.5 && ui.popups.is_empty() {
        return crate::popup::idle("prismshell-notifs");
    }
    let ft = th.frame_t;
    let r = th.frame_r;
    let rr = r.min(hh / 2.0);
    let cur = BIG_R.min(hh / 2.0);
    let body_w = CW + PAD * 2.0;
    let win_w = r + body_w;

    // карточки прижаты к низу ящика: пока он растёт, новые въезжают снизу
    // cards sit at the bottom of the drawer: while it grows, new ones come in from below
    let shown: Vec<&Notification> = ui.popups.iter().filter_map(|p| list.list().iter().find(|n| n.id() == p.id)).collect();
    let total: f32 = shown.iter().map(|n| card_height(n, POPUP)).sum::<f32>() + SPACING * shown.len().saturating_sub(1) as f32;
    let mut y = ft + (hh - PAD - total); // верх первой карточки от верха экрана / the first card's top from the screen top
    let menu_right = ft + body_w + 8.0;
    let mut cards: Vec<Box<dyn Widget>> = Vec::new();
    // каждая новая карточка выезжает из-под правой рамки пружиной / each new card slides out from under the right frame on a spring
    let ids: Vec<u32> = shown.iter().map(|n| n.id()).collect();
    for n in &shown {
        let st = Style { menu: MenuAt::Fixed(Anchor::Right { top: y.max(ft), right: menu_right }), ..POPUP };
        let k = ARRIVE.with(|a| {
            let mut a = a.borrow_mut();
            a.entry(n.id()).or_insert_with(|| {
                let mut an = crate::motion::enter(0.0);
                an.to(1.0);
                an
            }).value()
        });
        cards.push(Box::new(crate::motion::slide(card(&th, &hov, &ui, n, st, None), k, CW * 0.6, 0.0)));
        y += card_height(n, POPUP) + SPACING;
    }
    ARRIVE.with(|a| a.borrow_mut().retain(|id, _| ids.contains(id)));

    let list_col = Rectangle::new().width(body_w).height(hh).padding(PAD).align_child(amane::Start, amane::End)
        .child(Column::new(cards).gap(SPACING));
    let body = Rectangle::new()
        .width(body_w)
        .height(hh)
        .radius_bottom_left(cur)
        .clip()
        .on_hover(|inside| NotifUi::write().hovered = inside);
    // стекло: у верхней и правой рамок однотонно, свечение — в левом нижнем углу (glass.rs)
    // glass: solid by the top and right frames, the glow in the bottom left corner (glass.rs)
    let sw = crate::ui::screen().0;
    let body = crate::glass::dress(&th, body, body_w, hh, (sw - ft - body_w, ft), crate::glass::Spot::Corner(0.0, hh), list_col);

    let drawer = Column::new(children![
        Row::new(children![gap(r - rr, rr), ear(&th, rr, Corner::TopRight), body]).align(amane::Start),
        Row::new(children![gap(Parent, rr), ear(&th, rr, Corner::TopRight)]).width(win_w),
    ]);

    LayerWindow::new()
        .width(win_w)
        .height((hh + r).max(1.0))
        .anchor_vertical(Vertical::Top)
        .anchor_horizontal(Horizontal::Right)
        .margin(Margin { top: ft as i32, right: ft as i32, bottom: 0, left: 0 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .namespace("prismshell-notifs")
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
        .input_region(vec![InputArea { x: r as i32, y: 0, width: body_w as i32, height: hh.ceil() as i32 }])
        .child(drawer)
}

// ─── центр уведомлений (окошко из панели над колокольчиком) / the notification centre (a bar popup above the bell) ───

// центр открыт — всплывашки не нужны: всё и так видно в списке. Флаг, а не чтение Ui из обновления, — тот же довод про
// порядок блокировок, что и у списка заглушённых
// the centre is open, so no popups: everything is visible in the list anyway. A flag rather than reading Ui from the update,
// for the same lock-order reason as the muted list
static CENTER_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn mark_all_read() {
    let mut ui = NotifUi::write();
    ui.read_upto = ui.last_id;
}

// для close_all: оно держит Ui на запись, поэтому тут только флаг / for close_all: it holds Ui for writing, so only the flag here
pub fn center_closed_quietly() {
    CENTER_OPEN.store(false, std::sync::atomic::Ordering::Relaxed);
}

pub fn center_opened(open: bool) {
    CENTER_OPEN.store(open, std::sync::atomic::Ordering::Relaxed);
    if open {
        let mut ui = NotifUi::write();
        ui.read_upto = ui.last_id;
        ui.popups.clear();
    }
}

pub fn toggle_dnd() {
    let on = NotifUi::read().dnd;
    set_dnd(None, !on);
}

// «не беспокоить»: включить (на время или пока не выключат) / выключить
// DND: turn on (for a while or until turned off) / turn off
pub fn set_dnd(for_: Option<Duration>, on: bool) {
    let mut ui = NotifUi::write();
    ui.dnd = on;
    ui.dnd_until = if on { for_.map(|d| Instant::now() + d) } else { None };
    if on {
        // включили — висящие всплывашки (кроме срочных) прячем / turned on: hide the open popups (except urgent ones)
        ui.popups.retain(|p| p.critical);
    }
}

// сколько ещё осталось «не беспокоить» на время / how much timed DND is left
pub fn dnd_left(ui: &NotifUi) -> String {
    let Some(u) = ui.dnd_until else { return String::new() };
    let m = u.saturating_duration_since(Instant::now()).as_secs().div_ceil(60);
    if m >= 60 { format!("{}{}{}{}", m / 60, t(" ч "), m % 60, t(" мин")) } else { format!("{m}{}", t(" мин")) }
}

// до 8 утра / until 8 in the morning
pub fn until_morning() -> Duration {
    use chrono::{Duration as CD, Local, Timelike};
    let now = Local::now();
    let mut target = now.with_hour(8).and_then(|t| t.with_minute(0)).and_then(|t| t.with_second(0)).unwrap_or(now);
    if target <= now {
        target += CD::days(1);
    }
    (target - now).to_std().unwrap_or(Duration::from_secs(8 * 3600))
}

// напомнить: убрать сейчас и прислать то же самое заново через время / remind: dismiss now and send the same again later
pub fn remind(n: &Notification, after: Duration) {
    let (app, summary, body, id) = (n.app_name().to_string(), plain(n.summary()), plain(n.body()), n.id());
    Notifications::dismiss(id);
    std::thread::spawn(move || {
        std::thread::sleep(after);
        let app = if app.is_empty() { String::from("prismshell") } else { app };
        crate::sys::run(&["notify-send", "-a", &app, &summary, &body]);
    });
}

// сколько непрочитанных — для колокольчика на панели / how many are unread, for the bell on the bar
pub fn unread(ui: &NotifUi, list: &Notifications) -> usize {
    list.list().iter().filter(|n| n.id() > ui.read_upto).count()
}

pub fn unmute(app: &str) {
    let list: Vec<String> = crate::theme::muted_apps().into_iter().filter(|a| a.as_str() != app).collect();
    crate::theme::set_setting("mutedApps", serde_json::json!(list));
}


pub fn center(th: &Theme, w: f32, h: f32) -> Rectangle {
    center_page(th, w, h).finish("notif-center-page", w, h)
}

// центр уведомлений: заголовок с «не беспокоить» и очисткой, заглушённые приложения, история по новизне.
// avail — сколько места под список (в окне — вся высота, во всплывашке — сколько не жалко)
// the notification centre: a heading with "do not disturb" and clearing, muted apps, the history newest first.
// avail: how much room the list gets (the whole height in a window, a sensible amount in the popup)
pub fn center_page(th: &Theme, w: f32, avail: f32) -> crate::kit::Page {
    use crate::kit::{icon_btn, page_head, empty_card, Page};
    let hov = Hover::read();
    let ui = NotifUi::read();
    let list = Notifications::read();
    let muted = th.muted_apps.clone();
    let inner_w = w - crate::kit::DPAD * 2.0;
    let mut pg = Page::new();

    let total = list.list().len();
    let new = unread(&ui, &list);
    let sub = if ui.dnd { t("не беспокоить").to_string() }
              else if total == 0 { String::new() }
              else if new > 0 { format!("{total}{} · {new}{}", t(" в истории"), t(" новых")) }
              else { format!("{total}{}", t(" в истории")) };
    let mut btns: Vec<Box<dyn Widget>> = Vec::new();
    if total > 0 {
        btns.push(Box::new(icon_btn(th, &hov, "nc-clear", "bin", false, Notifications::clear)));
    }
    if crate::apps::popup_app().is_some() {
        btns.push(Box::new(icon_btn(th, &hov, "nc-window", "open_in_full", false, || crate::apps::open(crate::apps::App::Notifs))));
    }
    // «не беспокоить» — плавающая кнопка в углу, как главные выключатели других менеджеров (неко, 14.11: «плавающая кнопка — это
    // режим „не беспокоить“»); включён — акцентом и перечёркнутым колокольчиком / "do not disturb" is the floating button in the
    // corner, like the other managers' main switches (neko, 14 Nov: "the floating button is do-not-disturb"); on: the accent and a
    // crossed-out bell
    pg.add(page_head(th, t("Уведомления"), &sub, btns, None), 32.0);

    // заглушённые приложения — свёрнуты в одну строку «заглушены · N»; раскрыл — по строке на приложение с кнопкой «разрешить»
    // (неко: «надо наконец нормально сделать отображение замьюченных приложений… кнопку для отображения заглушённых»)
    // muted apps fold into one "muted · N" row; unfold it for a row per app with an "allow" button (neko: "finally do the muted
    // apps display properly… a button to show the muted ones")
    if !muted.is_empty() {
        let open = SHOW_MUTED.with(std::cell::Cell::get);
        let id = "nc-muted";
        let rh = 34.0;
        let head = Rectangle::new().width(inner_w).height(rh).radius(Full)
            .fill(if hov.is(id) { th.tonal_hi() } else { th.surface.c() })
            .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 }).align_child(amane::Start, Center)
            .cursor(Pointer)
            .on_hover(move |inside| Hover::set(id, inside))
            .on_click(|_| {
                SHOW_MUTED.with(|c| c.set(!c.get()));
                amane::request_frame();
            })
            .child(Row::new(children![
                icon("bell_off", 12.0, th.text_dim.c()),
                gap(8.0, 1.0),
                label(format!("{} · {}", t("заглушены"), muted.len()), 12.0, th.text.c()),
                gap(Parent, 1.0),
                icon(if open { "chevron_up" } else { "chevron_down" }, 12.0, th.text_dim.c()),
            ]).width(Parent).align(Center));
        pg.add(head, rh);
        if open {
            for app in &muted {
                let a = app.clone();
                let bid = crate::ui::id(format!("nc-unmute-{app}"));
                let bw = crate::ui::text_width(t("разрешить"), 11.0) + 24.0;
                let allow = Rectangle::new().width(bw).height(26.0).radius(Full)
                    .fill(if hov.is(bid) { th.tonal_hi() } else { th.tonal() })
                    .align_child(Center, Center).cursor(Pointer)
                    .on_hover(move |inside| Hover::set(bid, inside))
                    .on_click(move |_| unmute(&a))
                    .child(label(t("разрешить"), 11.0, th.text.c()));
                pg.add(Rectangle::new().width(inner_w).height(32.0).padding(Padding { top: 0.0, right: 4.0, bottom: 0.0, left: 32.0 })
                    .align_child(amane::Start, Center)
                    .child(Row::new(children![
                        label(app.clone(), 12.0, th.text_dim.c()).elide(),
                        gap(Parent, 1.0),
                        allow,
                    ]).width(Parent).align(Center)), 32.0);
            }
        }
    }

    if total == 0 {
        pg.add(empty_card(th, inner_w, if ui.dnd { "bell_off" } else { "bell" },
                          if ui.dnd { crate::l10n::v("тихо: новые уведомления не всплывают", "не беспокоить. уведомления копятся тут и молчат.") } else { crate::l10n::v("тут пусто — новых уведомлений нет", "тут ничего нет. возможно, скоро что-нибудь появится.") }), 56.0);
    } else {
        // новые сверху; держим не больше 60; высоту списка прикидываем по числу карточек
        // newest on top; at most 60; the list height is estimated from the number of cards
        let st = Style { width: inner_w, lines: 3, menu: MenuAt::Pointer };
        // по порядку: старые сверху, новое въезжает снизу (неко, 15.12, по рисунку); держим последние 60
        // in order: old ones on top, a new one comes in at the bottom (neko, 15 Dec, after the drawing); the last 60 are kept
        let all = list.list();
        let shown: Vec<&Notification> = all.iter().skip(all.len().saturating_sub(60)).collect();
        let count = shown.len();
        let outer = 22.0;
        let inner = crate::parts::TILE_R_IN;
        let now = std::time::Instant::now();
        // новое въезжает снизу: высота растёт, у бывшей нижней плитки нижние углы стягиваются в стык (неко, 15.12)
        // a new one comes in at the bottom: the height grows, and the former bottom tile's bottom corners shrink into a joint
        // (neko, 15 Dec)
        let mut total_h = 0.0;
        let mut animating = false;
        let cards: Vec<Box<dyn Widget>> = shown.iter().enumerate().map(|(k, n)| {
            let born = SEEN.with(|m| {
                let mut m = m.borrow_mut();
                let fresh = m.is_empty();
                *m.entry(n.id()).or_insert_with(|| if fresh { now - Duration::from_secs(10) } else { now })
            });
            let t_in = (now.duration_since(born).as_secs_f32() / 0.34).min(1.0);
            let k_in = 1.0 - (1.0 - t_in).powi(3);
            if t_in < 1.0 {
                animating = true;
            }
            let top = crate::motion::morph_soft(crate::ui::id(format!("nc-top-{}", n.id())), k == 0);
            let bottom = crate::motion::morph_soft(crate::ui::id(format!("nc-bot-{}", n.id())), k + 1 == count);
            let c = (inner + (outer - inner) * top, inner + (outer - inner) * bottom);
            let h = card_height(n, st);
            total_h += h * k_in + crate::parts::TILE_GAP;
            let body = card(th, &hov, &ui, n, st, Some(c));
            Box::new(Rectangle::new().width(inner_w).height((h * k_in).max(0.0)).clip().opacity(k_in)
                .child(body.translate(0.0, (1.0 - k_in) * h * 0.35))) as Box<dyn Widget>
        }).collect();
        if animating {
            amane::request_frame();
        }
        let used = pg.h + crate::kit::DGAP + 2.0 * crate::kit::DPAD;
        // список занимает всё место до кнопки «не беспокоить»: по 84 px на карточку резало вторую пополам — у карточек с
        // кнопками действий выше (неко, 15.12) / the list takes all the room down to the do-not-disturb button: 84 px a card cut
        // the second one in half, cards with action buttons are taller (neko, 15 Dec)
        let list_h = (avail - used - crate::kit::FAB - crate::kit::DGAP).max(120.0);
        // список прижат к низу, пока его не листали вверх: новое всегда на виду / the list sticks to the bottom unless scrolled
        // up: the new one is always in sight
        let max = (total_h - list_h).max(0.0);
        let prev = PREV_MAX.with(|c| c.replace(max));
        let off = ScrollArea::offset("notif-center");
        if prev < 0.0 || off >= prev - 40.0 {
            ScrollArea::set_offset("notif-center", max);
        }
        pg.add(ScrollArea::new("notif-center", Column::new(cards).gap(crate::parts::TILE_GAP).width(Parent)).width(Parent).height(list_h), list_h);
    }
    let dnd = ui.dnd;
    drop(ui);
    drop(list);
    crate::kit::module_fab(th, &hov, &mut pg, "nc-dnd", crate::kit::Pic::Icon(if dnd { "bell_off" } else { "bell" }), dnd, |_| toggle_dnd());
    pg
}
