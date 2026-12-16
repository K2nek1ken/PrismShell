// мелкие строительные блоки интерфейса: значок, подпись, растущее поле ввода
// small interface building blocks: an icon, a label, a growing text input

use amane::{Color, Mask, Rectangle, Size, SvgIcon, Text, TextInput, Widget};

use crate::theme::{Theme, font};


// размер экрана — запоминает панель (она рисуется на каждом экране); нужен окнам без своего экрана, чтобы ставить меню
// the screen size: the bar remembers it (it's drawn on every screen); windows without their own screen need it to place menus
static SCREEN: std::sync::Mutex<(f32, f32)> = std::sync::Mutex::new((1920.0, 1080.0));

pub fn set_screen(w: f32, h: f32) {
    if let Ok(mut s) = SCREEN.lock() {
        *s = (w, h);
    }
}

pub fn screen() -> (f32, f32) {
    SCREEN.lock().map(|s| *s).unwrap_or((1920.0, 1080.0))
}

// значок: svg в квадрате; size — как раньше кегль значка в шрифте, квадрат чуть больше (у svg поля внутри)
// an icon: an svg in a square; size is the old font size of the icon, the square a little bigger (the svg has margins inside)
pub fn icon(name: &str, size: f32, color: Color) -> SvgIcon {
    SvgIcon::new(crate::icons::get(name), icon_side(name, size)).color(color)
}

// у svg-значков одинаковые поля, так что поправки под отдельные значки (как было со шрифтом) не нужны
// svg icons share the same margins, so per-icon corrections (as with the font) aren't needed.
// Кегли остались от шрифта: значок там занимал ~0.62 кегля, у svg рисунок ~0.83 квадрата; на глаз лучше всего квадрат в старый кегль
// The sizes are left over from the font: an icon took ~0.62 of the size there, an svg's drawing ~0.83 of its square; by eye a square of the old size reads best
// Мелкие значки растут вместе с текстом (см. fs), крупные — картинки, их размер задаёт раскладка
// Small icons grow along with the text (see fs); big ones are pictures, and the layout sets their size
pub fn icon_side(_name: &str, size: f32) -> f32 {
    let s = if size <= 20.0 {
        match crate::theme::text_step() {
            0 => size,
            2 => size + 3.0,
            _ => size + 2.0,
        }
    } else {
        size
    };
    s.round().max(8.0)
}

// заголовок — в том же виде, что часы: жирно, крупно, шрифтом заголовков («Текст и язык → Шрифт заголовков и часов»).
// Заголовки окон, разделов настроек, приветствие борда и все часы шелла идут через эту функцию, поэтому контраст
// «крупный заголовок — спокойный текст» везде одинаковый
// a heading looks like the clock: bold, big, in the heading font ("Text and language → Heading and clock font"). Window
// headings, settings sections, the dashboard greeting and every clock in the shell go through this function, so the
// "big heading, calm text" contrast is the same everywhere
pub fn heading(s: impl Into<String>, size: f32, color: Color) -> Text {
    Text::new(s.into()).font(crate::theme::head_font()).size(fs(size)).weight(amane::Weight::Bold).color(color)
}

// часы: PrismFont, жирный, как заголовок / clocks: PrismFont in bold, like a heading
pub fn clock(s: impl Into<String>, size: f32, color: Color) -> Text {
    Text::new(s.into()).font(crate::theme::clock_font()).size(fs(size)).weight(amane::Weight::Bold).color(color)
}

// ширина часов — «табличная»: каждая цифра считается как самая широкая цифра шрифта, так что поле не дёргается от
// «11:11» к «00:00» (у шрифта часов цифры разной ширины) / the clock's width is "tabular": every digit counts as the font's
// widest digit, so the field doesn't twitch from "11:11" to "00:00" (the clock font's digits have different widths)
pub fn clock_width(s: &str, size: f32) -> f32 {
    let cell = digit_cell(size);
    s.chars().map(|ch| if ch.is_ascii_digit() { cell } else { clock_glyph_w(&ch.to_string(), size) }).sum()
}

fn clock_glyph_w(s: &str, size: f32) -> f32 {
    match Text::new(s.to_string()).font(crate::theme::clock_font()).size(fs(size)).weight(amane::Weight::Bold).width() {
        amane::Size::Fixed(w) => w,
        _ => s.chars().count() as f32 * size * 0.6,
    }
}

// самая широкая цифра шрифта часов этого кегля (запоминается) / the clock font's widest digit at this size (remembered)
fn digit_cell(size: f32) -> f32 {
    thread_local! {
        static CELLS: std::cell::RefCell<std::collections::HashMap<(String, u32), f32>> = Default::default();
    }
    let key = (crate::theme::clock_font().to_string(), fs(size).to_bits());
    CELLS.with(|c| {
        *c.borrow_mut().entry(key).or_insert_with(|| (0..10).map(|d| clock_glyph_w(&d.to_string(), size)).fold(0.0, f32::max))
    })
}

// часы с цифрами в ячейках одной ширины (цифра — по центру своей ячейки): ничего не ездит, когда меняется время
// a clock with its digits in equal cells (each digit centred in its cell): nothing shifts when the time changes
pub fn clock_tab(s: impl Into<String>, size: f32, color: Color) -> amane::Row {
    let s = s.into();
    let cell = digit_cell(size);
    let h = fs(size) * 1.3;
    let parts: Vec<Box<dyn Widget>> = s.chars().map(|ch| -> Box<dyn Widget> {
        let w = if ch.is_ascii_digit() { cell } else { clock_glyph_w(&ch.to_string(), size) };
        Box::new(Rectangle::new().width(w).height(h).align_child(amane::Center, amane::Center).child(clock(ch.to_string(), size, color)))
    }).collect();
    amane::Row::new(parts).align(amane::Center)
}

// кегль на экране (docs/dev/DESIGN.md, раздел 3.1, «воздух»). Числа в коде — кегли «компактного» вида, с которого всё начиналось;
// «обычный» прибавляет 2 и не даёт тексту стать мельче 12, «крупный» — 4 и не мельче 14. Самый мелкий текст растёт
// сильнее всего: 9 → 12, 11 → 13, 13 → 15, а заголовки почти не меняются. Все подписи, абзацы, поля ввода и замеры ширины
// идут через эту функцию, поэтому раскладка, которая меряет текст, растёт вместе с ним
// the on-screen font size (docs/dev/DESIGN.md, section 3.1, "air"). Numbers in the code are the sizes of the "compact" look everything
// started from; "normal" adds 2 and keeps text from going below 12, "large" adds 4 and no smaller than 14. The smallest text
// grows the most: 9 → 12, 11 → 13, 13 → 15, while headings barely change. Every label, paragraph, text input and width
// measurement goes through this function, so a layout that measures its text grows along with it
pub fn fs(size: f32) -> f32 {
    match crate::theme::text_step() {
        0 => size,
        2 => (size + 4.0).max(14.0),
        _ => (size + 2.0).max(12.0),
    }
}

// абзац: переносится по словам в ширину w (длинное слово — по буквам), высота — ровно по строкам. max — сколько строк
// самое большее (0 — сколько понадобится), не влезло — «…» в конце. Это основной способ писать текст в известной ширине:
// однострочный label — только для коротких подписей и чисел
// a paragraph: wrapped by words to the width w (a long word by letters), the height exactly as many lines as it takes. max is
// the most lines (0 — as many as needed), past that a "…" at the end. This is the main way to put text into a known width:
// the one-line label is only for short captions and numbers
pub fn para(s: impl Into<String>, size: f32, color: Color, w: f32, max: usize) -> Rectangle {
    let (tx, h) = para_text(s.into(), size, w, max);
    Rectangle::new().width(w).height(h).child(tx.color(color))
}

// то же, строки по центру / the same, the lines centred
pub fn para_c(s: impl Into<String>, size: f32, color: Color, w: f32, max: usize) -> Rectangle {
    let (tx, h) = para_text(s.into(), size, w, max);
    Rectangle::new().width(w).height(h).child(tx.center().color(color))
}

// абзац моноширинным шрифтом — для мини-консоли / a paragraph in the monospace font, for the mini console
pub fn para_mono(s: impl Into<String>, size: f32, color: Color, w: f32, max: usize) -> Rectangle {
    let mut tx = Text::new(s.into()).font(crate::theme::MONO_FONT).size(fs(size)).weight(amane::Weight::Bold).wrap();
    if max > 0 {
        tx = tx.max_lines(max).elide();
    }
    let h = tx.height_in(w.max(1.0));
    Rectangle::new().width(w).height(h).child(tx.color(color))
}

// сколько займёт абзац по высоте / how tall a paragraph will be
pub fn para_h(s: &str, size: f32, w: f32, max: usize) -> f32 {
    para_text(s.to_string(), size, w, max).1
}

fn para_text(s: String, size: f32, w: f32, max: usize) -> (Text, f32) {
    let mut tx = Text::new(s).font(font()).size(fs(size)).weight(crate::theme::base_weight()).wrap();
    if max > 0 {
        tx = tx.max_lines(max).elide();
    }
    let h = tx.height_in(w.max(1.0));
    (tx, h)
}

// жирный абзац по центру / a bold centred paragraph
pub fn para_cb(s: impl Into<String>, size: f32, color: Color, w: f32, max: usize) -> Rectangle {
    let mut tx = Text::new(s.into()).font(font()).size(fs(size)).weight(amane::Weight::Bold).wrap().center();
    if max > 0 {
        tx = tx.max_lines(max).elide();
    }
    let h = tx.height_in(w.max(1.0));
    Rectangle::new().width(w).height(h).child(tx.color(color))
}

// жирный абзац / a bold paragraph
pub fn para_b(s: impl Into<String>, size: f32, color: Color, w: f32, max: usize) -> Rectangle {
    let mut tx = Text::new(s.into()).font(font()).size(fs(size)).weight(amane::Weight::Bold).wrap();
    if max > 0 {
        tx = tx.max_lines(max).elide();
    }
    let h = tx.height_in(w.max(1.0));
    Rectangle::new().width(w).height(h).child(tx.color(color))
}

pub fn label(s: impl Into<String>, size: f32, color: Color) -> Text {
    Text::new(s).font(font()).size(fs(size)).weight(crate::theme::base_weight()).color(color)
}

// ширина надписи этим шрифтом / the width of a label in this font
pub fn text_width(s: &str, size: f32) -> f32 {
    match Text::new(s).font(font()).size(fs(size)).weight(crate::theme::base_weight()).width() {
        Size::Fixed(w) => w,
        Size::Parent => 0.0,
    }
}

// поле ввода, которое растёт вместе с текстом — от min до max. Нужно в настройках и в VPN:
// длинный адрес или ключ должен быть виден целиком, а не вылезать за рамку
// a text input that grows with its text, from min to max. Needed in the settings and the VPN panel:
// a long address or key must be fully visible instead of spilling past the frame
pub fn grow_input(id: &'static str, size: f32, min: f32, max: f32) -> (TextInput, f32) {
    let text = TextInput::text(id);
    // запас на курсор и пару букв вперёд, чтобы поле не «прыгало» на каждой букве
    // room for the cursor and a couple of letters ahead, so the field doesn't "jump" on every letter
    let want = text_width(&text, size) + fs(size) * 1.5;
    // места меньше минимума (окно ещё не получило размер) — просто минимум / less room than the minimum (the window has no size yet): just the minimum
    let w = want.clamp(min, max.max(min));
    (TextInput::new(id).size(fs(size)).width(w), w)
}

// ─── «ящики» из рамки / "drawers" out of the frame ───
// Ящик (OSD, уведомления) выезжает из рамки и стыкуется с ней без шва: там, где край ящика встречает рамку, —
// вогнутый уголок-«ушко». Ушко — квадрат цвета рамки, из которого маской вырезан скруглённый прямоугольник:
// скругление маски на углу X оставляет закрашенным как раз угол X, с вогнутой дугой
// A drawer (OSD, notifications) slides out of the frame and joins it without a seam: where the drawer's edge meets the frame
// there's a concave corner "ear". An ear is a frame-coloured square with a rounded rectangle cut out by a mask:
// rounding the mask's corner X leaves exactly corner X filled, with a concave arc
#[derive(Clone, Copy)]
#[allow(dead_code)] // левые углы — для ящиков слева и разделённой панели / left corners: for left drawers and the split bar
pub enum Corner {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
}

pub fn ear(t: &Theme, size: f32, filled: Corner) -> Rectangle {
    ear_c(t.frame, size, filled)
}

// то же с цветом рамки напрямую (когда тема уже отпущена) / the same with the frame colour given directly (when the theme is
// already released)
pub fn ear_c(frame: crate::theme::Rgba, size: f32, filled: Corner) -> Rectangle {
    let size = size.max(0.0);
    let mask = Rectangle::new().width(size).height(size).fill(Mask);
    let mask = match filled {
        Corner::TopLeft => mask.radius_top_left(size),
        Corner::TopRight => mask.radius_top_right(size),
        Corner::BottomRight => mask.radius_bottom_right(size),
        Corner::BottomLeft => mask.radius_bottom_left(size),
    };
    Rectangle::new().width(size).height(size).fill(frame.c()).child(mask)
}

// размер окна для раскладки: пока композитор молчит (0 × 0) — обычный размер окна, а любой названный — как есть, даже узкий:
// раньше узкое окно (три колонки в тайлинге) раскладывалось как 900 × 600 и обрезалось
// the window size for the layout: while the compositor is silent (0 × 0), the window's usual size; any size it names is used
// as is, even a narrow one: a narrow window (three tiled columns) used to be laid out as 900 × 600 and got cut off
pub fn window_size_or(usual: (f32, f32)) -> (f32, f32) {
    let (w, h) = amane::window_size();
    if w < 1.0 || h < 1.0 { usual } else { (w.max(200.0), h.max(160.0)) }
}

// картинка, которую показывают маленькой: в память идёт уменьшенная копия, а не весь файл (обложка 3000 px — это 36 МБ
// пикселей ради кружка в 56 px). Размер копии — из ряда 64, 128, 256…2048 с запасом на HiDPI: анимация размера не плодит
// копию на каждый кадр, а лишние копии Аманэ держит в бюджете (патч 21)
// a picture shown small: memory gets a shrunk copy, not the whole file (a 3000 px cover is 36 MB of pixels for a 56 px
// circle). The copy's size comes from the series 64, 128, 256…2048 with room for HiDPI: a size animation doesn't make a copy
// per frame, and Amane keeps the spare copies within a budget (patch 21)
fn copy_side(v: f32) -> u32 {
    let need = (v * 2.0).max(64.0);
    let mut side = 64u32;
    while (side as f32) < need && side < 2048 {
        side *= 2;
    }
    side
}

pub fn small_cover(path: impl Into<std::path::PathBuf>, w: f32, h: f32) -> amane::Image {
    amane::Image::cover(path).thumbnail(copy_side(w), copy_side(h))
}

pub fn small_contain(path: impl Into<std::path::PathBuf>, w: f32, h: f32) -> amane::Image {
    amane::Image::contain(path).thumbnail(copy_side(w), copy_side(h))
}

// пустое место заданного размера / empty space of a given size
pub fn gap(w: impl Into<Size>, h: impl Into<Size>) -> Rectangle {
    Rectangle::new().width(w).height(h)
}

pub fn volume_icon(volume: u8, muted: bool) -> &'static str {
    if muted || volume == 0 {
        "vol_off"
    } else if volume < 50 {
        "vol_down"
    } else {
        "vol_up"
    }
}

// постоянные имена для наведения и полей: одно и то же имя — одна и та же строка, сколько бы кадров ни рисовали.
// Раньше были массивы на N имён (новый раздел — и выход за край, шелл падал) и Box::leak на каждый кадр (утечка)
// stable names for hover and fields: the same name is the same string however many frames get drawn.
// There used to be arrays of N names (a new section went past the end and crashed the shell) and Box::leak every frame (a leak)
// имя остаётся в памяти навсегда — поэтому в имени только то, чего конечное число (номер строки, раздел, кнопка), и никогда
// чужие данные, которых набегает без конца (PID, MAC-адреса вокруг, номера уведомлений)
// the name stays in memory for good, so a name only holds what there's a finite number of (a row number, a section, a
// button), never outside data that keeps coming (PIDs, the MAC addresses around, notification numbers)
pub fn id(name: impl AsRef<str>) -> &'static str {
    use std::collections::HashSet;
    use std::sync::{Mutex, OnceLock};
    static NAMES: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let name = name.as_ref();
    let mut set = NAMES.get_or_init(|| Mutex::new(HashSet::new())).lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(s) = set.get(name) {
        return s;
    }
    let s: &'static str = Box::leak(name.to_string().into_boxed_str());
    set.insert(s);
    s
}

// колесо и тачпад — целыми шагами. Колесо даёт по строке за щелчок, тачпад — дробные кусочки по пикселям, и раньше каждый
// кусочек был целым шагом (список на тачпаде улетал), а событие «пальцы остановились» с нулём считалось шагом вверх (список
// дёргался туда-сюда, пока держишь пальцы). Теперь кусочки копятся до целой строки; смена направления или пауза сбрасывают
// остаток. Плюс — вниз (как Scroll.y). key — у каждого места свой счётчик
// the wheel and the touchpad in whole steps. A wheel gives a line per click, a touchpad fractional bits by pixels, and every
// bit used to be a whole step (a list flew away on the touchpad), while the "fingers stopped" event with a zero counted as a
// step up (the list jerked back and forth while the fingers rested). Now the bits add up to a whole line; a direction change
// or a pause resets the remainder. Positive is down (like Scroll.y). key: each place has its own counter
pub fn steps(key: &'static str, dy: f32) -> i32 {
    thread_local! {
        static ACC: std::cell::RefCell<std::collections::HashMap<&'static str, (f32, std::time::Instant)>> = Default::default();
    }
    if dy.abs() < 1e-4 {
        return 0;
    }
    ACC.with(|a| {
        let mut a = a.borrow_mut();
        let e = a.entry(key).or_insert((0.0, std::time::Instant::now()));
        if e.1.elapsed() > std::time::Duration::from_millis(400) || (e.0 != 0.0 && e.0.signum() != dy.signum()) {
            e.0 = 0.0;
        }
        e.0 += dy;
        e.1 = std::time::Instant::now();
        let n = e.0.trunc();
        e.0 -= n;
        n as i32
    })
}

// ─── размер интерфейса / the interface size ───

// общий размер интерфейса (неко: «возможность настроить размер интерфейса — кнопок, текста в настройках»): окно строится в
// меньшем (или большем) «логическом» размере и рисуется увеличенным — растёт всё разом, текст и значки рисуются в новом
// размере, а не растягиваются картинкой / the overall interface size (neko: "being able to set the UI size: buttons, text in the
// settings"): a window is laid out at a smaller (or bigger) "logical" size and drawn enlarged: everything grows at once, text
// and icons are drawn at the new size rather than stretched as a picture
pub fn zoom_k() -> f32 {
    (crate::theme::setting_num("uiScale", 100.0) as f32 / 100.0).clamp(0.75, 1.6)
}

// мини-менеджеры: ещё и вслед за высотой панели (60 px — как есть), выключается (неко: «размер UI мини-менеджеров тоже зависит
// от высоты панели… с возможностью отключения») / the mini-managers: also following the bar height (60 px is as is), can be
// switched off (neko: "the mini-managers' UI size also depends on the bar height… with a way to switch it off")
pub fn popup_k(bar_h: f32) -> f32 {
    let bar = if crate::theme::setting_bool("popupFollowBar", true) { (bar_h / 60.0).clamp(0.8, 1.4) } else { 1.0 };
    (zoom_k() * bar).clamp(0.75, 1.8)
}

// содержимое, построенное в логическом размере w×h, — увеличенным в k раз от левого верхнего угла / content laid out at the
// logical w×h, drawn k times bigger from the top-left corner
pub fn zoomed(w: f32, h: f32, k: f32, child: impl Widget + 'static) -> Rectangle {
    if (k - 1.0).abs() < 0.001 {
        return Rectangle::new().width(w).height(h).child(child);
    }
    Rectangle::new().width((w * k).round()).height((h * k).round()).align_child(amane::Start, amane::Start)
        .child(Rectangle::new().width(w).height(h).origin(0.0, 0.0).scale(k).child(child))
}

