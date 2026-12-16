// символы пароля фигурками M3E (неко): каждый набранный символ — случайная фигура Material 3 Expressive, через миг она
// сжимается в точку, как на Pixel. Один код на все места, где вводят пароль: блокировка, Wi-Fi (мини-менеджер и быстрые
// настройки), дальше — окна с запросом пароля. У каждого поля своя память фигур (id), чтобы они не путались
// password characters as M3E shapes (neko): each typed character is a random Material 3 Expressive shape that shrinks into a
// dot a moment later, as on Pixel. One piece of code for every place a password is typed: the lock screen, Wi-Fi (the
// mini-manager and quick settings), password prompts next. Each field has its own memory of shapes (id) so they don't mix

use std::cell::RefCell;
use std::collections::HashMap;
use std::time::Instant;

use amane::{Canvas, Center, Color, Rectangle, Row, Shape, Stack, TextInput, Widget};

use crate::shapes::M3;

// фигуры M3E, из которых выбираем (без полукруга и веера — неко убрал) / the M3E shapes we pick from (no semicircle or fan: neko dropped them)
const KINDS: [M3; 16] = [
    M3::Circle, M3::Square, M3::Pill, M3::Triangle, M3::Arrow, M3::Diamond, M3::ClamShell,
    M3::VerySunny, M3::Sunny, M3::Cookie6, M3::Cookie7, M3::Cookie9, M3::Cookie12, M3::Clover8, M3::SoftBurst, M3::Flower,
];

thread_local! {
    // когда появился каждый символ и какая у него фигура — по полям / when each character appeared and its shape, per field
    static CHARS: RefCell<HashMap<String, Vec<(Instant, usize)>>> = RefCell::new(HashMap::new());
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    1.0 - (1.0 - x).powi(3)
}

// случайная фигура, не такая, как предыдущая / a random shape, not the same as the previous one
fn pick(prev: Option<usize>) -> usize {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
    let mut k = (nanos ^ (nanos >> 7).wrapping_mul(2654435761)) % KINDS.len();
    if Some(k) == prev {
        k = (k + 1 + nanos % (KINDS.len() - 1)) % KINDS.len();
    }
    k
}

// забыть фигуры поля (после проверки пароля или отмены) / forget a field's shapes (after a check or a cancel)
pub fn clear(id: &str) {
    CHARS.with(|c| {
        c.borrow_mut().remove(id);
    });
}

// ряд фигурок для len символов поля id: размер s, не шире max_w (лишние слева не видны)
// the row of shapes for the field id's len characters: size s, no wider than max_w (extra ones on the left aren't shown)
pub fn row(id: &str, color: Color, len: usize, max_w: f32, s: f32) -> Row {
    let now = Instant::now();
    let mut animating = false;
    let items: Vec<Box<dyn Widget>> = CHARS.with(|c| {
        let mut map = c.borrow_mut();
        let chars = map.entry(id.to_string()).or_default();
        while chars.len() < len {
            let prev = chars.last().map(|(_, k)| *k);
            chars.push((now, pick(prev)));
        }
        chars.truncate(len);
        let fit = ((max_w / (s * 1.15 + 4.0)) as usize).max(1);
        let skip = chars.len().saturating_sub(fit);
        chars.iter().skip(skip).map(|(at, kind)| -> Box<dyn Widget> {
            let ms = now.duration_since(*at).as_millis() as f32;
            let grow = ease(ms / 160.0);
            let morph = ease((ms - 340.0) / 160.0);
            if morph < 1.0 {
                animating = true;
            }
            let fig = s * grow * (1.0 - morph);
            // точка — крупная, как середина круглой фигуры страницы на панели (неко: «точки слишком мелкие»): ~55 % фигуры,
            // а не треть / the dot is big, like the middle of the bar's round page shape (neko: "the dots are too small"): ~55 %
            // of the shape rather than a third
            let dot = s * (1.0 - morph * 0.45) * 1.0;
            let mut layers: Vec<Box<dyn Widget>> = Vec::new();
            if fig > 0.5 {
                let h = fig / 2.0;
                layers.push(Box::new(Rectangle::new().width(s).height(s).align_child(Center, Center)
                    .child(Canvas::new().width(fig).height(fig).shapes(vec![Box::new(crate::shapes::path(KINDS[*kind], h, h, h, 0.0).fill(color)) as Box<dyn Shape>]))));
            }
            if morph > 0.0 {
                layers.push(Box::new(Rectangle::new().width(s).height(s).align_child(Center, Center)
                    .child(Rectangle::new().width(dot).height(dot).radius(amane::Round).fill(Color::rgba(color.red(), color.green(), color.blue(), (color.alpha() as f32 * morph.clamp(0.0, 1.0)) as u8)))));
            }
            // ширина ужимается вместе с фигуркой / the width shrinks with the shape
            let w = s * (1.3 - 0.15 * morph);
            Box::new(Rectangle::new().width(w).height(s).align_child(Center, Center).child(Stack::new(layers)))
        }).collect()
    });
    if animating {
        amane::request_frame();
    }
    Row::new(items).gap(4.0).align(Center)
}

// поле пароля w × h: само поле прозрачное и ловит ввод, а видно фигурки (или подсказку, пока пусто)
// a password field w × h: the field itself is transparent and takes the input, while the shapes show (or a hint while empty)
pub fn field(id: &'static str, input: TextInput, w: f32, h: f32, color: Color, hint: Box<dyn Widget>) -> Rectangle {
    let len = TextInput::text(id).chars().count();
    let shown: Box<dyn Widget> = if len > 0 {
        Box::new(row(id, color, len, w, (h * 0.5).round()))
    } else {
        clear(id);
        hint
    };
    Rectangle::new().width(w).height(h).child(Stack::new(vec![
        Box::new(Rectangle::new().width(w).height(h).align_child(amane::Start, Center).child(shown)),
        Box::new(Rectangle::new().width(w).height(h).opacity(0.0).align_child(amane::Start, Center).child(input.password())),
    ]))
}
