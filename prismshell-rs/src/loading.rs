// Индикатор «загружается» по M3 Expressive LoadingIndicator (неко скинул разбор: joebirch.co, «Material 3 Expressive for Compose:
// Loading Indicator»). Набор фигур — как в androidx (LoadingIndicatorDefaults.IndeterminateIndicatorPolygons): мягкий взрыв,
// печенька-9, пятиугольник, таблетка, «солнечно», печенька-4, круг. Каждая фигура перетекает в следующую (через круг, как наши
// переключатели), всё время поворачиваясь; на подложке — вариант Contained. Тайминги свои: смена фигуры раз в 650 мс, полный
// оборот — около 4.7 с; в androidx они могут отличаться.
// A "loading" indicator after M3 Expressive's LoadingIndicator (neko sent a write-up: joebirch.co, "Material 3 Expressive for
// Compose: Loading Indicator"). The shape set is androidx's (LoadingIndicatorDefaults.IndeterminateIndicatorPolygons): soft burst,
// 9-cookie, pentagon, pill, sunny, 4-cookie, circle. Each shape morphs into the next (through a circle, like our switches) while
// turning all the time; the Contained variant sits on a plate. Our own timing: a shape change every 650 ms, a full turn in about
// 4.7 s; androidx's may differ.

use amane::{Canvas, Rectangle, Shape, Widget};

use crate::shapes::M3;
use crate::theme::Theme;

const SHAPES: [M3; 7] = [M3::SoftBurst, M3::Cookie9, M3::Pentagon, M3::Pill, M3::Sunny, M3::Cookie4, M3::Circle];
const STEP_MS: f32 = 650.0;
const TURN_MS: f32 = 4666.0;

thread_local! {
    static START: std::time::Instant = std::time::Instant::now();
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// фигура на ходе t (мс) радиусом r вокруг (cx, cy) / the shape at time t (ms), radius r about (cx, cy)
fn shape_at(t: f32, cx: f32, cy: f32, r: f32) -> amane::Path {
    let step = (t / STEP_MS).floor();
    let k = ease((t - step * STEP_MS) / STEP_MS * 1.4);
    let i = step as usize % SHAPES.len();
    let (a, b) = (SHAPES[i], SHAPES[(i + 1) % SHAPES.len()]);
    // поворот: ровный оборот плюс четверть на каждую смену фигуры / the turn: a steady spin plus a quarter per shape change
    // prismshell (patch 63): без вращения — только смена фигур / without spinning: only the shape changes
    let steady = if crate::motion::spins() { t / TURN_MS * 360.0 } else { 0.0 };
    let turn = steady + (step + k) * 90.0;
    if k < 0.5 {
        crate::iconshape::toward_circle_turned(a, cx, cy, r, k * 2.0, turn)
    } else {
        crate::iconshape::toward_circle_turned(b, cx, cy, r, (1.0 - k) * 2.0, turn)
    }
}

// d — сторона; contained — на круглой подложке (фигура 38/48 от неё, как у M3) / d is the side; contained puts it on a round
// plate (the shape is 38/48 of it, as in M3)
pub fn indicator(th: &Theme, d: f32, contained: bool) -> Rectangle {
    let t = if crate::motion::reduced() { 0.0 } else { START.with(|s| s.elapsed().as_secs_f32() * 1000.0) };
    amane::request_frame();
    let r = if contained { d * 38.0 / 48.0 / 2.0 } else { d / 2.0 };
    let ink = th.accent.c();
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
    if contained {
        shapes.push(Box::new(Shape::fill(crate::shapes::path(M3::Circle, d / 2.0, d / 2.0, d / 2.0, 0.0), crate::parts::mix_color(th.surface_hi.c(), th.accent.c(), 0.25))));
    }
    shapes.push(Box::new(Shape::fill(shape_at(t, d / 2.0, d / 2.0, r * 0.92), ink)));
    Rectangle::new().width(d).height(d).child(Box::new(Canvas::new().width(d).height(d).shapes(shapes)) as Box<dyn Widget>)
}
