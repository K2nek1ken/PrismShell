// окошко, растущее из панели над своей кнопкой (как BarPopup в старом шелле): быстрые настройки, Wi-Fi, Bluetooth,
// звук, батарея, центр уведомлений. Растёт вверх из панели и стыкуется с ней вогнутыми «ушками» по бокам.
// Клик мимо (невидимая ловушка из menu.rs) или Esc — закрыть
// a popup growing out of the bar above its button (like BarPopup in the old shell): quick settings, Wi-Fi, Bluetooth,
// sound, battery, the notification centre. It grows up out of the bar and joins it with concave "ears" on both sides.
// A click outside (the invisible catcher from menu.rs) or Esc closes it

use std::cell::Cell;

use amane::{
    Color, Horizontal, InputArea, Key, Keyboard, Layer, LayerWindow, Margin, Monitor, Padding, Parent, Rectangle, Service,
    Vertical, Zone,
};

use crate::menu::Anchor;
use crate::state::{Pop, Ui};
use crate::theme::Theme;

const BIG_R: f32 = 28.0;
// окошко подгоняется по содержимому, но не выше этого / the popup fits its content, but no taller than this
pub const MAX_H: f32 = 640.0;

thread_local! {
    // где у окошка кнопка на панели (по последнему щелчку) / where a popup's bar button is (from the last click)
    static LAST_X: std::cell::RefCell<std::collections::HashMap<Pop, f32>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

// x для открытия командой (сочетание клавиш, ipc pop): над кнопкой, если по ней уже щёлкали, иначе у правого края, где
// кнопки системы. Раньше — всегда 160 px слева, прямо над меню (неко, 15.12: «это баг какой-то?»)
// the x for opening by command (a shortcut, ipc pop): over the button if it was clicked before, else by the right edge where
// the system buttons are. It used to be always 160 px from the left, right over the menu (neko, 15 Dec: "is this a bug?")
pub fn command_x(pop: Pop) -> f32 {
    LAST_X.with(|m| m.borrow().get(&pop).copied()).unwrap_or_else(|| crate::ui::screen().0 - 140.0)
}

// открыть/закрыть над кнопкой: x — центр кнопки от левого края экрана
// open/close above a button: x is the button's centre from the screen's left edge
pub fn toggle(pop: Pop, monitor: &str, x: f32) {
    LAST_X.with(|m| m.borrow_mut().insert(pop, x));
    let mut ui = Ui::write();
    if ui.pop == Some(pop) {
        ui.pop = None;
        crate::motion::go(&mut ui.pop_k, 0.0);
        drop(ui);
        crate::notif::center_opened(false);
        return;
    }
    // открыто другое окошко — оно пропадает сразу, а новое вырастает из панели заново / another popup is open: it goes at
    // once, and the new one grows out of the bar afresh
    let other = ui.pop.is_some();
    ui.close_all();
    ui.pop = Some(pop);
    ui.pop_monitor = monitor.to_string();
    ui.pop_x = x;
    if other {
        ui.pop_k = crate::motion::enter(0.0);
    }
    crate::motion::go(&mut ui.pop_k, 1.0);
    drop(ui);
    opened(pop);
}

// из быстрых настроек — в менеджер, на том же месте / from quick settings into a manager, in the same spot
pub fn switch(pop: Pop) {
    let mut ui = Ui::write();
    ui.pop = Some(pop);
    crate::motion::go(&mut ui.pop_k, 1.0);
    drop(ui);
    opened(pop);
}

fn opened(pop: Pop) {
    crate::notif::center_opened(pop == Pop::Notifs);
    match pop {
        Pop::Wifi => crate::net::refresh(),
        Pop::Bt => crate::bt::refresh(),
        _ => {}
    }
}

pub fn close() {
    let mut ui = Ui::write();
    ui.pop = None;
    crate::motion::go(&mut ui.pop_k, 0.0);
    drop(ui);
    crate::notif::center_opened(false);
    crate::qs::closed();
}

// где курсор в карточке (от её левого верхнего угла) и где сама карточка на экране — чтобы меню по ПКМ
// открывалось прямо под курсором (а у правого края — влево от него)
// where the cursor is in the card (from its top-left corner) and where the card itself is on screen, so the right-click
// menu opens right under the cursor (and to the left of it near the right edge)
thread_local! {
    static POINTER: Cell<(f32, f32)> = const { Cell::new((0.0, 0.0)) };
    static ORIGIN: Cell<(f32, f32, f32)> = const { Cell::new((0.0, 0.0, 0.0)) };
    static LAST: Cell<Option<Pop>> = const { Cell::new(None) };
    // где и какого размера окно было открыто: (экран, ширина, высота, отступ слева, снизу) / where and how big the window was
    // when open: (the screen, width, height, left and bottom margin)
    static GEOM: Cell<Option<(&'static str, f32, f32, i32, i32)>> = const { Cell::new(None) };
    static HEIGHT: std::cell::RefCell<(Option<Pop>, amane::Animation)> = std::cell::RefCell::new((None, crate::motion::fast_spatial(0.0)));
}

// при смене страницы и пока окошко выезжает — сразу нужная высота, при изменении содержимого в открытом — плавно. Пока
// выезжает, содержимое ещё догружается (яркость, устройства): высота шла за ним своей анимацией поверх выезда, и окошко
// «шагало» (неко, 16.12: «быстрые настройки при появлении шагают»)
// on a page switch and while the popup slides out, the right height at once; when the content of an open one changes,
// smoothly. While it slides out the content is still coming in (brightness, devices): the height chased it with an animation
// of its own on top of the slide, and the popup "stepped" (neko, 16 Dec: "the quick settings step as they appear")
fn follow_height(pop: Pop, target: f32, opening: bool) -> f32 {
    HEIGHT.with(|h| {
        let mut h = h.borrow_mut();
        if h.0 != Some(pop) || opening {
            h.0 = Some(pop);
            h.1 = amane::Animation::new(target).duration(std::time::Duration::from_millis(300)).easing(amane::Easing::Out);
        }
        h.1.to(target);
        h.1.value()
    })
}

// курсор в обычном окне шелла (VPN, сеть, настройки…): (app_id, x, y от угла окна). Где само окно на экране, Wayland
// программе не говорит, а mango — говорит; без этого меню по ПКМ в окне открывалось там, где была последняя всплывашка
// the pointer in a regular shell window (VPN, network, settings…): (app_id, x, y from the window's corner). Wayland doesn't
// tell a program where its window is on screen, but mango does; without this a right-click menu in a window opened where the
// last popup had been
thread_local! {
    static WIN_POINTER: Cell<Option<(&'static str, f32, f32)>> = const { Cell::new(None) };
}

pub fn track_window_pointer(id: &'static str, x: f32, y: f32) {
    WIN_POINTER.with(|c| c.set(Some((id, x, y))));
}

pub fn pointer_anchor() -> Anchor {
    if let Some((id, px, py)) = WIN_POINTER.with(|c| c.get()) {
        let m = crate::mango::Mango::read();
        // окно есть — от его угла; закрыто — как раньше / the window exists: from its corner; closed: as before
        if let Some(c) = m.clients.iter().filter(|c| c.appid == id).max_by_key(|c| c.focused) {
            let (ox, oy) = m.origins.get(&c.monitor).copied().unwrap_or((0, 0));
            let (sw, sh) = crate::ui::screen();
            return Anchor::BottomLeft { left: (c.x - ox) as f32 + px, bottom: sh - ((c.y - oy) as f32 + py), screen_w: sw };
        }
    }
    let (px, py) = POINTER.with(|c| c.get());
    let (left, bottom, screen_w) = ORIGIN.with(|c| c.get());
    Anchor::BottomLeft { left: left + px, bottom: bottom - py, screen_w }
}

// страница окошка: содержимое известной высоты (окошко подгоняется по нему) / the popup's page: content of known height (the popup fits it)
fn page(pop: Pop, th: &Theme, ui: &Ui, max_h: f32) -> crate::kit::Page {
    use crate::apps::{App, set_popup};
    set_popup(match pop {
        Pop::Wifi => Some(App::Wifi),
        Pop::Bt => Some(App::Bt),
        Pop::Audio => Some(App::Audio),
        Pop::Notifs => Some(App::Notifs),
        Pop::Battery => Some(App::Power),
        Pop::Vpn => Some(App::Vpn),
        Pop::Qs => None,
    });
    let w = size(pop).0;
    match pop {
        Pop::Notifs => crate::notif::center_page(th, w, max_h),
        Pop::Qs => crate::qs::main_page(th, w),
        Pop::Wifi => crate::qs::wifi_build(th, ui, w, true),
        Pop::Bt => crate::qs::bt_build(th, w, true),
        Pop::Audio => crate::qs::audio_page(th, w),
        Pop::Battery => crate::qs::battery_page(th, w),
        Pop::Vpn => crate::vpnui::page(th, w),
    }
}

// размер окошка: списочные менеджеры (сеть, Bluetooth, звук, уведомления, VPN) — шире, ниже и постоянной высоты: список
// прокручивается внутри, а не растягивает окошко, и пустой список оставляет пустоту, а не сжимает менеджер до одной надписи
// (неко: «делаем их шире, ниже… постоянную высоту. пускай лучше будут пустоты»). Питание и быстрые настройки — по содержимому
// the popup's size: the list managers (network, Bluetooth, sound, notifications, VPN) are wider, lower and of a constant height:
// the list scrolls inside instead of stretching the popup, and an empty list leaves room rather than shrinking the manager to
// one caption (neko: "we make them wider, lower… a constant height. better to have empty room"). Power and the quick settings
// follow their content
pub const LIST_W: f32 = 460.0;
pub const LIST_H: f32 = 400.0;

fn size(pop: Pop) -> (f32, Option<f32>) {
    match pop {
        // «Питание» — той же ширины, что остальные менеджеры (редизайн 13.11), высота — по содержимому / "Power" is as wide as the other managers (the 13 Nov redesign), its height follows the content
        Pop::Battery => (LIST_W, None),
        Pop::Qs => (LIST_W, None),
        _ => (LIST_W, Some(LIST_H)),
    }
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let th = crate::glass::themed(&Theme::read());
    let ui = Ui::read();
    let k = ui.pop_k.value();
    // закрывается — дорисовываем то, что было открыто, пока не схлопнется / while closing, keep drawing what was open until it collapses
    let shown = ui.pop.or(if k > 0.01 { LAST.with(|c| c.get()) } else { None });
    let Some(pop) = shown else {
        // закрыто — окно остаётся прежнего размера и места, только пустое и прозрачное для щелчков, как у борда. Раньше оно
        // сжималось до 1×1 и при каждом открытии растягивалось заново: новые буферы видеокарты, mango перестраивал размытие
        // под новый размер — отсюда лаги при открытии-закрытии и чёрный «фантом» без содержимого (неко, 16.12)
        // closed: the window keeps its size and place, only empty and click-through, like the board's. It used to shrink to 1×1
        // and stretch again at every opening: new GPU buffers, mango rebuilt the blur for the new size; hence the lag on opening
        // and closing and the black content-less "phantom" (neko, 16 Dec)
        return match GEOM.with(|g| g.get()) {
            Some((mon, w, h, left, bottom)) if mon == crate::ui::id(monitor.name.clone()) => crate::popup::park(LayerWindow::new()
                .width(w)
                .height(h)
                .anchor_vertical(Vertical::Bottom)
                .anchor_horizontal(Horizontal::Left)
                .margin(Margin { top: 0, right: 0, bottom, left })
                .layer(Layer::Overlay)
                .space(Zone::Ignore)
                .namespace("prismshell-barpop")),
            _ => crate::popup::idle("prismshell-barpop"),
        };
    };
    // пустое имя — открыто не с панели (самопроверка без mango): на любом экране / an empty name: opened not from the bar
    // (the self-test without mango): on any screen
    if !ui.pop_monitor.is_empty() && ui.pop_monitor != monitor.name {
        return crate::popup::idle("prismshell-barpop");
    }
    LAST.with(|c| c.set(Some(pop)));
    // размер: вслед за панелью и общим размером интерфейса (ui::popup_k); страница строится в логическом размере lw×lh и
    // рисуется увеличенной / the size: following the bar and the overall UI size (ui::popup_k); the page is laid out at the
    // logical lw×lh and drawn enlarged
    let zk = crate::ui::popup_k(th.bar_h);
    let (lw, fixed_h) = size(pop);
    let max_h = MAX_H.min(monitor.height as f32 - th.bar_h - 2.0 * th.frame_t - 40.0);
    let lmax = max_h / zk;
    let pg = page(pop, &th, &ui, fixed_h.unwrap_or(lmax).min(lmax));
    // высота плавно идёт за содержимым (питание, быстрые настройки) или постоянная (списки) / the height follows the content
    // smoothly (power, quick settings) or is constant (the lists)
    let lh = follow_height(pop, fixed_h.unwrap_or_else(|| pg.natural()).clamp(120.0, lmax), ui.pop.is_some() && k < 0.97);
    let (cw, ch) = ((lw * zk).round(), (lh * zk).round());
    let r = th.frame_r;
    // пружина может чуть перелететь — но не выше окна (оно выше тела на скругление) / the spring may overshoot a little, but
    // not past the window (it's taller than the body by the rounding)
    let hh = (ch * k).min(ch + r * 0.9);
    let sw = monitor.width as f32;
    let cr = r.min(hh);
    let cur = BIG_R.min(hh / 2.0);
    // карточка над кнопкой; у края экрана — прилегает к боковой рамке / the card sits above the button; at the screen's edge
    // it docks to the side frame
    let (x0, edge) = crate::popup::bar_place(&th, ui.pop_x, cw, sw);
    ORIGIN.with(|c| c.set((x0, th.bar_h + ch, sw)));

    let content = Rectangle::new().width(cw).height(ch).opacity(((k - 0.25) / 0.6).clamp(0.0, 1.0))
        .translate(0.0, if crate::motion::reduced() { 0.0 } else { 14.0 * (1.0 - k.min(1.0)) })
        .child(crate::ui::zoomed(lw, lh, zk, pg.finish("barpop-page", lw, lh)));
    let card = Rectangle::new()
        .width(cw)
        .height(hh)
        .clip()
        .align_child(amane::Start, amane::Start)
        .on_move(|p| {
            POINTER.with(|c| c.set((p.x, p.y)));
            WIN_POINTER.with(|c| c.set(None));
        });
    // стекло: у панели однотонно, к свободной стороне — свечение (glass.rs) / glass: solid by the bar, a glow towards the free side
    let sh = monitor.height as f32;
    let card = crate::glass::dress_grow(&th, card, cw, hh, ch, (x0, sh - th.bar_h - hh), crate::glass::glow_spot(edge, cw), content);

    let row = crate::popup::bar_drawer(&th, card, cw, edge, cr, cur);
    let (ix, iw, above) = crate::popup::bar_input(x0, cw, edge, cr);
    // окно выше тела на скругление: над прижатым окошком сидит «ухо» к рамке / the window is taller than the body by the
    // rounding: an "ear" to the frame sits above a docked popup
    let win_h = ch + r;

    // окно — ровно по форме, а не во всю ширину экрана: каждый кадр видеокарта считает только эти пиксели (неко, 15.11:
    // VPN лагал — всплывашка 1920×358 стоила 5–20 мс на кадр, в ширину карточки — вчетверо меньше). Левый край окна — на
    // целом пикселе, дробный остаток уходит в отступ / the window is exactly the shape, not the screen's width: every frame
    // the GPU only works these pixels (neko, 15 Nov: the VPN lagged, a 1920×358 popup cost 5–20 ms a frame; card-wide it's a
    // quarter of that). The window's left edge on a whole pixel, the fraction goes into the padding
    let pad = crate::popup::bar_pad(x0, edge, cr);
    let left = pad.floor().max(0.0);
    let win_w = (iw + (pad - left)).ceil();

    GEOM.with(|g| g.set(Some((crate::ui::id(monitor.name.clone()), win_w, win_h, left as i32, th.bar_h as i32))));
    LayerWindow::new()
        .width(win_w)
        .height(win_h)
        .anchor_vertical(Vertical::Bottom)
        .anchor_horizontal(Horizontal::Left)
        .margin(Margin { top: 0, right: 0, bottom: th.bar_h as i32, left: left as i32 })
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if ui.pop.is_some() { Keyboard::OnDemand } else { Keyboard::None })
        .namespace("prismshell-barpop")
        .on_key(|key| {
            if key == Key::Escape && !crate::menu::esc_first() {
                close();
            }
        })
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
        .input_region(vec![InputArea {
            x: (ix - left).max(0.0) as i32,
            y: (win_h - hh - above) as i32,
            width: iw as i32,
            height: (hh + above).ceil() as i32,
        }])
        .child(
            Rectangle::new()
                .width(Parent)
                .height(Parent)
                .fill(Color::TRANSPARENT)
                .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: pad - left })
                .align_child(amane::Start, amane::End)
                .child(row),
        )
}
