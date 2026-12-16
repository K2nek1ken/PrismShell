// рамка экрана: сплошная полоса цвета рамки по краям, с вогнутыми скруглёнными углами внутрь, переходит в нижнюю панель.
// Рисуется одним окном поверх окон («Top»), клики сквозь него проходят: это прямоугольник цвета рамки с вырезанной
// дыркой-маской со скруглёнными углами. Окно кончается там, где начинается панель, поэтому нижние углы дырки
// получаются вогнутыми прямо над панелью.
// Отдельно — три невидимых окна по краям, которые резервируют место (окна приложений не заезжают под рамку)
// the screen frame: a solid band of the frame colour along the edges, with concave rounded inner corners, flowing into the bottom bar.
// It's drawn by one window above windows ("Top") that clicks pass through: a frame-coloured rectangle with a rounded mask
// hole cut out. The window ends where the bar begins, so the hole's bottom corners come out concave right above the bar.
// Separately, three invisible windows along the edges reserve space (app windows don't slide under the frame)

use amane::{
    Full, Horizontal, Layer, LayerWindow, Mask, Monitor, Padding, Parent, Rectangle, Vertical, Zone,
};

use amane::Service;

use crate::theme::Theme;

pub fn view(monitor: &Monitor) -> LayerWindow {
    let t = Theme::read();
    let ft = t.frame_t;
    // широкий экран: рамка идёт до низа экрана тонкой полоской, а панель — отростком из неё (bar::wide_span) / an ultrawide
    // screen: the frame runs to the bottom of the screen as a thin strip, and the bar is an outgrowth from it (bar::wide_span)
    let wide = crate::bar::wide_span(monitor.width as f32, monitor.height as f32).is_some();

    // панель уезжает (правка стола) — рамка тянется за ней вниз и замыкается снизу тонкой полосой, как по бокам (рисунок неко,
    // 15.12). Окно во весь экран, а рисуется только до верха панели: ниже — прозрачно, панель видна
    // the bar slides away (desk editing): the frame stretches down after it and closes at the bottom with a thin band like the
    // sides (neko's drawing, 15 Dec). The window is full screen but paints only down to the bar's top: below that it's clear,
    // the bar shows
    let k = if wide { 0.0 } else { crate::bar::desk_hidden() };
    let sh = monitor.height as f32;
    let painted = if wide { sh } else { (sh - t.bar_h * (1.0 - k)).round() };
    let bottom = if wide { ft } else { (ft * k).round() };
    LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Top)
        .space(Zone::Ignore)
        .click_through()
        .namespace("prismshell-frame")
        .child(
            Rectangle::new()
                .width(Parent)
                .height(painted)
                .fill(t.frame.c())
                .padding(Padding { top: ft, right: ft, bottom, left: ft })
                .child(Rectangle::new().width(Parent).height(Parent).radius(t.frame_r).fill(Mask)),
        )
}

// невидимые полоски, которые держат место под рамкой / invisible strips that keep room for the frame
pub fn edge_top(_monitor: &Monitor) -> LayerWindow {
    let t = Theme::read();
    LayerWindow::new()
        .width(Full)
        .height(t.frame_t)
        .anchor_vertical(Vertical::Top)
        .layer(Layer::Top)
        .space(Zone::Reserve)
        .click_through()
        .namespace("prismshell-edge")
        .child(Rectangle::new().width(Parent).height(Parent))
}

pub fn edge_left(_monitor: &Monitor) -> LayerWindow {
    let t = Theme::read();
    LayerWindow::new()
        .width(t.frame_t)
        .height(Full)
        .anchor_horizontal(Horizontal::Left)
        .layer(Layer::Top)
        .space(Zone::Reserve)
        .click_through()
        .namespace("prismshell-edge")
        .child(Rectangle::new().width(Parent).height(Parent))
}

pub fn edge_right(_monitor: &Monitor) -> LayerWindow {
    let t = Theme::read();
    LayerWindow::new()
        .width(t.frame_t)
        .height(Full)
        .anchor_horizontal(Horizontal::Right)
        .layer(Layer::Top)
        .space(Zone::Reserve)
        .click_through()
        .namespace("prismshell-edge")
        .child(Rectangle::new().width(Parent).height(Parent))
}
