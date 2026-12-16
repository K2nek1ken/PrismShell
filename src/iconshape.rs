// формы значков (неко): у значков в меню приложений — подложка фигурой Material 3, как темы значков на Pixel; сам значок
// вписан в сплошную середину фигуры с отступом. По умолчанию формы нет. Папка в избранном — та же фигура, а раскрывается
// так (неко): фигура растёт и одновременно превращается в круг, дальше как без формы — круг перетекает в прямоугольник со
// скруглениями (favgrid::folder_panel)
// icon shapes (neko): icons in the app menu get a Material 3 shape as a backing, as Pixel's icon themes do; the icon itself is
// fitted into the shape's solid middle with a margin. There's no shape by default. A favourites folder is the same shape and opens
// like this (neko): the shape grows while turning into a circle, then as without a shape the circle flows into a rounded
// rectangle (favgrid::folder_panel)

use amane::{Color, Path, Rectangle, Widget};

use crate::shapes::{self, M3};
use crate::theme::{Rgba, Theme, from_hsl, to_hsl};

// что можно выбрать в настройках: (ключ, подпись) / what can be chosen in the settings: (key, label)
// цветок убран: под значком он не читается (неко, 15.12); кто его выбирал — получает печеньку / the flower is gone: it
// doesn't read under an icon (neko, 15 Dec); whoever had it gets the cookie
pub const CHOICES: [(&str, &str); 9] = [
    ("none", "без формы"),
    ("square", "квадрат"),
    ("diamond", "ромб"),
    ("circle", "круг"),
    ("cookie", "печенька"),
    ("clover", "клевер"),
    ("burst", "взрыв"),
    ("sunny", "солнышко"),
    ("cat", "кошка"),
];

// фигуры для страниц на панели, когда у всех одна (`pageShape`): (ключ, подпись); «разные» — у каждой своя
// the shapes for the bar's pages when they all share one (`pageShape`): (key, label); "vary" gives each its own
pub const PAGE_CHOICES: [(&str, &str); 13] = [
    ("vary", "разные"),
    ("circle", "круг"),
    ("square", "квадрат"),
    ("diamond", "ромб"),
    ("triangle", "треугольник"),
    ("pill", "пилюля"),
    ("cookie", "печенька"),
    ("clover", "клевер"),
    ("flower", "цветок"),
    ("burst", "взрыв"),
    ("sunny", "солнышко"),
    ("verysunny", "очень солнечное"),
    ("cat", "кошка"),
];

// фигура по ключу настроек / a shape by its settings key
pub fn by_key(key: &str) -> Option<M3> {
    Some(match key {
        "square" => M3::Square,
        "circle" => M3::Circle,
        "diamond" => M3::Diamond,
        "triangle" => M3::Triangle,
        "pill" => M3::Pill,
        "cookie" => M3::Cookie9,
        "clover" => M3::Clover8,
        "flower" => M3::Flower,
        "burst" => M3::SoftBurst,
        "sunny" => M3::Sunny,
        "verysunny" => M3::VerySunny,
        "cat" => M3::Cat,
        _ => return None,
    })
}

// выбранная форма значков; None — без формы / the chosen icon shape; None means no shape
pub fn current(th: &Theme) -> Option<M3> {
    let k = th.s("iconShape");
    by_key(if k == "flower" { "cookie" } else { &k })
}

// подложка — светлый тон акцента, как белые подложки Pixel, только в цвет системы / the backing: a light accent tone, like
// Pixel's white backings, only in the system's colour
// prismshell (20.11): подложка — в акценте, а не почти белая (неко: «стоит красить фигуры иконок в акцент»). Со значками в цвет
// акцента (iconTint) она тёмная, а рисунок светлый — иначе светлый тон на светлом тоне сливается
// the backing is in the accent, not nearly white (neko: "the icon shapes should be painted in the accent"). With icons in the
// accent colour (iconTint) it's dark and the drawing light; otherwise a light tone on a light tone blends together
// prismshell (patch 62): со значками в цвет акцента подложка — тёмный акцент, близкий к цвету рамок и трея (неко): светлота
// пилюль панели и трея (frame_hi), оттенок акцента, насыщенность — рамки плюс немного акцента; на светлой теме чуть темнее рамки
// prismshell (patch 62): with icons in the accent colour the backing is a dark accent close to the colour of the frame and the
// tray (neko): the lightness of the bar's and the tray's pills (frame_hi), the accent's hue, the saturation the frame's plus a
// little of the accent's; on the light theme a bit darker than the frame
pub fn plate(th: &Theme) -> Color {
    if crate::tint::enabled(th) { tinted_plate(th.frame_hi, th.accent, crate::theme::light()).c() } else { th.tone(0.74, 0.85) }
}

fn tinted_plate(frame_hi: Rgba, accent: Rgba, light: bool) -> Rgba {
    let (_, frame_s, frame_l) = to_hsl(frame_hi);
    let (accent_h, accent_s, _) = to_hsl(accent);
    from_hsl(accent_h, (frame_s + accent_s * 0.35).min(0.55), if light { frame_l - 0.03 } else { frame_l + 0.025 })
}

// сторона значка внутри фигуры размером size: квадрат значка помещается в сплошную середину / the icon's side inside a shape
// size across: the icon's square fits the solid middle
pub fn inset(shape: M3, size: f32) -> f32 {
    // у кошки ближайшая к центру точка — ямка между ушами, а сама мордочка широкая: значок берёт мордочку
    // the cat's point closest to the centre is the dip between the ears, while the face itself is wide: the icon takes the face
    if shape == M3::Cat {
        return (size * 0.56).round();
    }
    ((shapes::inner(shape) * 0.74).min(0.7) * size).round()
}

// child на подложке формы shape размером size / child on a shape backing size across
pub fn on_plate(shape: M3, size: f32, fill: Color, child: impl Widget + 'static) -> Rectangle {
    crate::deco::form_with(size, shape, 0.0, fill, child)
}

// значок программы на подложке формы, если форма выбрана: inner получает сторону значка внутри; None — формы нет, рисуй как
// раньше. Одно место для меню приложений, панели задач и уведомлений
// an app icon on the shape backing if a shape is chosen: inner gets the icon's side inside; None means no shape, draw as before.
// One place for the app menu, the taskbar and notifications
pub fn shaped(th: &Theme, size: f32, inner: impl FnOnce(f32) -> Rectangle) -> Option<Rectangle> {
    let shape = current(th)?;
    Some(on_plate(shape, size, plate(th), inner(inset(shape, size))))
}

// контур формы радиусом r вокруг (cx, cy), на долю b превращённый в круг: каждая точка контура подтягивается к окружности
// вдоль своего луча / the shape's outline, radius r about (cx, cy), turned into a circle by the share b: each outline point is
// pulled to the circle along its own ray
pub fn toward_circle(shape: M3, cx: f32, cy: f32, r: f32, b: f32) -> Path {
    toward_circle_turned(shape, cx, cy, r, b, 0.0)
}

// то же, повёрнутое на turn градусов / the same, turned by turn degrees
pub fn toward_circle_turned(shape: M3, cx: f32, cy: f32, r: f32, b: f32, turn: f32) -> Path {
    let b = b.clamp(0.0, 1.0);
    let mut path = Path::new();
    for (i, (x, y)) in shapes::points(shape, cx, cy, r, turn).into_iter().enumerate() {
        let (dx, dy) = (x - cx, y - cy);
        let d = (dx * dx + dy * dy).sqrt().max(1e-4);
        let k = (d + (r - d) * b) / d;
        let (px, py) = (cx + dx * k, cy + dy * k);
        path = if i == 0 { path.move_to(px, py) } else { path.line_to(px, py) };
    }
    path.close()
}

#[cfg(test)]
mod tests {
    use super::*;

    // the backing keeps the accent's hue and the lightness of the frame's pills, so it sits next to the bar and the tray
    #[test]
    fn tinted_backing_is_a_dark_accent_near_the_frame() {
        let frame_hi = Rgba(0x2a, 0x25, 0x2c, 255);
        let accent = Rgba(0xc7, 0x9b, 0xff, 255);

        let (frame_h, _, frame_l) = to_hsl(frame_hi);
        let (accent_h, _, _) = to_hsl(accent);
        let (plate_h, plate_s, plate_l) = to_hsl(tinted_plate(frame_hi, accent, false));

        assert!((plate_h - accent_h).abs() < 3.0, "hue {plate_h} vs the accent's {accent_h} (the frame's {frame_h})");
        assert!((plate_l - frame_l).abs() < 0.05, "lightness {plate_l} vs the frame's {frame_l}");
        assert!(plate_s > 0.1 && plate_l < 0.3, "still a dark, visibly tinted colour: s {plate_s}, l {plate_l}");

        // on the light theme it goes a little darker than the frame instead
        let (_, _, light_l) = to_hsl(tinted_plate(Rgba(0xe4, 0xe0, 0xe8, 255), accent, true));
        assert!(light_l < to_hsl(Rgba(0xe4, 0xe0, 0xe8, 255)).2);
    }
}
