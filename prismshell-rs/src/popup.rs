// общее для всплывающих окон: пустое окно, подъём наверх, место у бара / shared by the popups: an idle window, raising to the
// top, the place next to the bar

use amane::{
    Column, Layer, LayerWindow, Rectangle, Row, children,
};

use crate::theme::Theme;

pub fn park(win: LayerWindow) -> LayerWindow {
    win.click_through().keyboard(amane::Keyboard::None).child(Rectangle::new().width(1.0).height(1.0))
}

pub fn idle(namespace: &'static str) -> LayerWindow {
    LayerWindow::new()
        .width(1.0)
        .height(1.0)
        .layer(Layer::Overlay)
        .click_through()
        .namespace(namespace)
        .child(Rectangle::new().width(1.0).height(1.0))
}

// ─── поднять наверх при появлении / raise to the top when it appears ───
// Окна одного слоя композитор складывает по порядку создания, и меню могло оказаться ПОД дашбордом. Поэтому при каждом
// появлении окно получает новую метку — Аманэ делает ему свежую поверхность, и она ложится поверх всех (патч 9)
// The compositor stacks windows of one layer in creation order, and a menu could end up UNDER the dashboard. So on every
// appearance the window gets a new token: Amane makes it a fresh surface, which lands above everything (patch 9)
thread_local! {
    static RAISED: std::cell::RefCell<std::collections::HashMap<&'static str, (bool, u32)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn raise(ns: &'static str, win: LayerWindow) -> LayerWindow {
    let token = RAISED.with(|r| {
        let mut r = r.borrow_mut();
        let e = r.entry(ns).or_insert((false, 0));
        if !e.0 {
            e.0 = true;
            e.1 = e.1.wrapping_add(1).max(1);
        }
        e.1
    });
    win.raise(token)
}

// окно спряталось — в следующий раз снова поднять / the window hid: raise it again next time
pub fn lowered(ns: &'static str) {
    RAISED.with(|r| {
        if let Some(e) = r.borrow_mut().get_mut(ns) {
            e.0 = false;
        }
    });
}

// ─── окошки над панелью / popups above the bar ───

// Где стоит окошко над панелью: по центру над своей кнопкой, а если упирается в край экрана — прилегает к боковой рамке
// (как меню приложений к левой), без щели с торчащими обоями. Возвращает левый край и сторону, к которой прижато.
// Where a popup above the bar sits: centred over its button, and if it runs into the screen's edge it docks to the side
// frame (like the app menu to the left one), with no gap of wallpaper showing. Returns the left edge and the docked side.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Edge {
    None,
    Left,
    Right,
}

pub fn bar_place(th: &Theme, center: f32, w: f32, sw: f32) -> (f32, Edge) {
    let (ft, r) = (th.frame_t, th.frame_r);
    let x = center - w / 2.0;
    // широкий экран: окошко не выходит за отросток панели, а не прижимается к краю экрана / an ultrawide screen: the popup stays
    // within the bar's outgrowth instead of docking to the screen's edge
    if let Some((ox, bw)) = crate::bar::wide_span(sw, crate::ui::screen().1) {
        return (x.clamp(ox + r, (ox + bw - w - r).max(ox + r)), Edge::None);
    }
    // «уши» к панели должны влезать между окошком и рамкой; не влезают — прижимаемся / the ears to the bar must fit
    // between the popup and the frame; if they don't, dock
    let room = 2.0 * r + 8.0;
    if x + w > sw - ft - room {
        (sw - ft - w, Edge::Right)
    } else if x < ft + room {
        (ft, Edge::Left)
    } else {
        (x, Edge::None)
    }
}

// Форма окошка: тело со скруглёнными верхними углами и вогнутыми «ушами» к панели; прижатое к рамке — без скругления с
// той стороны и с вогнутым «ухом» сверху, где тело встречает рамку. Слева от формы — `bar_pad` до её начала.
// The popup's shape: the body with rounded top corners and concave "ears" to the bar; docked to the frame, no rounding on
// that side and a concave "ear" on top where the body meets the frame. `bar_pad` is the room left of the shape.
pub fn bar_drawer(th: &Theme, body: Rectangle, w: f32, edge: Edge, cr: f32, big: f32) -> Column {
    use crate::ui::{Corner, ear};
    match edge {
        Edge::None => Column::new(children![
            Row::new(children![ear(th, cr, Corner::BottomRight), body.radius_top_left(big).radius_top_right(big), ear(th, cr, Corner::BottomLeft)])
                .align(amane::End),
        ]),
        Edge::Left => Column::new(children![
            Row::new(children![ear(th, cr, Corner::BottomLeft)]),
            Row::new(children![body.radius_top_right(big), ear(th, cr, Corner::BottomLeft)]).align(amane::End),
        ]),
        Edge::Right => Column::new(children![
            Row::new(children![Rectangle::new().width(w).height(cr), ear(th, cr, Corner::BottomRight)]),
            Row::new(children![ear(th, cr, Corner::BottomRight), body.radius_top_left(big)]).align(amane::End),
        ]),
    }
}

// отступ слева до формы и прямоугольник ввода (x, ширина, высота над телом) / the room left of the shape and the input
// rectangle (x, width, height above the body)
pub fn bar_pad(x0: f32, edge: Edge, cr: f32) -> f32 {
    if edge == Edge::Left { x0 } else { x0 - cr }
}

pub fn bar_input(x0: f32, w: f32, edge: Edge, cr: f32) -> (f32, f32, f32) {
    match edge {
        Edge::None => (x0 - cr, w + 2.0 * cr, 0.0),
        Edge::Left => (x0, w + cr, cr),
        Edge::Right => (x0 - cr, w + cr, cr),
    }
}
