// мелочи (docs/dev/DESIGN.md, раздел 8 «Детали»): то, без чего работает, но с чем красиво. Неко: «нам не хватает деталей — из-за
// этого шелл выглядит скучным»; в его примере всё держится на разнице, которая видна сразу, и на мелочах, которые технически
// не нужны. Здесь — общие кирпичики, чтобы мелочи были одинаковыми везде, а не придумывались в каждом виджете заново:
// - подпись-надстрочник: капсом, вразрядку, тихим цветом («СЕЙЧАС ИГРАЕТ», «ПАМЯТЬ»);
// - волнистая полоса прогресса, как в Material 3 Expressive: пройденное — волной, которая течёт, пока играет, и
//   выпрямляется на паузе; оставшееся — тонкой линией с точкой в конце;
// - форма дня под большой цифрой: цветок, у которого каждый день своё число лепестков;
// - график-подложка: история значения заливкой под карточкой с цифрой;
// - большое число с маленькой единицей («29%» — где % в три раза мельче);
// - точки недели: прошедшие дни, сегодня (цветком дня) и будущие (тише).
// small things (docs/dev/DESIGN.md, section 8 "Details"): what works without them but looks beautiful with them. neko: "we lack details:
// that's why the shell looks boring"; in his example everything rests on a difference you see at once and on small things that
// aren't technically needed. Here are the shared bricks, so the small things are the same everywhere instead of being made up
// again in every widget:
// - an overline caption: capitals, letter-spaced, in a quiet colour ("NOW PLAYING", "MEMORY");
// - a wavy progress bar, as in Material 3 Expressive: what's played is a wave that flows while playing and straightens on
//   pause; what's left is a thin line with a dot at the end;
// - the day's form under a big number: a flower with its own petal count each day;
// - a background graph: the value's history as a fill under the card with the number;
// - a big number with a small unit ("29%" where % is three times smaller);
// - the week's dots: the past days, today (the day's flower) and the days ahead (quieter).

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::time::Instant;

use amane::{Canvas, Center, Color, Column, Parent, Path, Rectangle, Row, Shape, Stack, Text, Widget};

// подпись-надстрочник: капсом и вразрядку (по букве — у текста Аманэ нет межбуквенного интервала)
// an overline caption: capitals, letter-spaced (letter by letter: Amane's text has no letter spacing)
pub fn overline(s: &str, size: f32, color: Color) -> Row {
    let px = crate::ui::fs(size);
    let letters: Vec<Box<dyn Widget>> = s.to_uppercase().chars().map(|ch| {
        Box::new(Text::new(ch.to_string()).font(crate::theme::font()).size(px).weight(amane::Weight::Bold).color(color)) as Box<dyn Widget>
    }).collect();
    Row::new(letters).gap((px * 0.16).round().max(1.0)).align(Center)
}

thread_local! {
    // фаза волны: течёт, пока что-то играет / the wave's phase: it flows while something plays
    static WAVE: std::cell::Cell<(Option<Instant>, f32)> = const { std::cell::Cell::new((None, 0.0)) };
    // истории значений для графиков-подложек / value histories for background graphs
    static HIST: RefCell<HashMap<String, (Instant, VecDeque<f32>)>> = RefCell::new(HashMap::new());
}

fn wave_phase(flowing: bool) -> f32 {
    WAVE.with(|c| {
        let (last, mut p) = c.get();
        let now = Instant::now();
        if flowing && !crate::motion::reduced() {
            if let Some(last) = last {
                p = (p + now.duration_since(last).as_secs_f32().min(0.1) * std::f32::consts::TAU * 0.55) % std::f32::consts::TAU;
            }
            // следующий кадр — от часов кассеты, 30 в секунду / the next frame from the cassette's clock, 30 a second
            crate::carrier::tick();
        }
        c.set((Some(now), p));
        p
    })
}

// волнистый прогресс высотой h: пройденное — волной (течёт, пока playing), дальше — тонкая линия и точка в конце
// a wavy progress h tall: what's played is a wave (flowing while playing), then a thin line and a dot at the end
thread_local! {
    // размах волны каждой полосы (по её размеру): догоняет нужный / each bar's wave swing (keyed by its size): it catches up
    static WAVE_AMP: std::cell::RefCell<std::collections::HashMap<u32, (f32, std::time::Instant)>> = std::cell::RefCell::new(std::collections::HashMap::new());
}

// ─── полоски под прогрессом / the bars under the progress ───
// Вид плеера «полоски» (неко, 19.11, по картинке): тонкая прямая линия прогресса, а под ней ряд скруглённых квадратиков,
// которые прыгают под музыку (уровни cava). Сыгранная часть — акцентом, остаток — тише; тишина или пауза — ровные квадратики.
// Только прямоугольники, без путей vello, — дёшево даже на 30 кадрах
// the "bars" player look (neko, 19 Nov, from a picture): a thin straight progress line with a row of rounded squares under it
// that jump to the music (cava levels). The played part in the accent, the rest quieter; silence or pause: even squares. Only
// rectangles, no vello paths: cheap even at 30 frames
pub fn bars(w: f32, h: f32, frac: f32, playing: bool, played: Color, rest: Color) -> Rectangle {
    let f = frac.clamp(0.0, 1.0);
    let line_h = (h * 0.16).clamp(3.0, 6.0).round();
    let bars_h = (h - line_h - (h * 0.18).max(4.0)).max(4.0);
    let seg = (bars_h * 0.62).clamp(5.0, 14.0).round();
    let gap = (seg * 0.42).max(2.0).round();
    let n = ((w + gap) / (seg + gap)).floor().max(1.0) as usize;
    let lv = if playing { crate::visualizer::levels(n) } else { None };
    let line = Rectangle::new().width(w).height(line_h).radius(line_h / 2.0).fill(rest)
        .child(Rectangle::new().width((w * f).max(line_h)).height(line_h).radius(line_h / 2.0).fill(played));
    let row_w = n as f32 * seg + (n.saturating_sub(1)) as f32 * gap;
    let x0 = ((w - row_w) / 2.0).max(0.0);
    let mut cells: Vec<Box<dyn Widget>> = Vec::with_capacity(n);
    for i in 0..n {
        let level = lv.as_ref().map_or(0.0, |l| l[i].clamp(0.0, 1.0));
        // высота квантуется по 2 px — меньше лишних кадров на почти одинаковых уровнях / the height is quantised in 2 px steps:
        // fewer needless frames on nearly equal levels
        let bh = (seg + (bars_h - seg) * level.powf(0.8)).max(seg);
        let bh = ((bh / 2.0).round() * 2.0).min(bars_h);
        let x = x0 + i as f32 * (seg + gap);
        let done = (x + seg / 2.0) / w <= f;
        cells.push(Box::new(Rectangle::new().width(seg).height(bh).radius((seg * 0.3).min(bh / 2.0))
            .translate(x, ((bars_h - bh) / 2.0).round()).fill(if done { played } else { Color::rgba(played.red(), played.green(), played.blue(), (f32::from(played.alpha()) * 0.45) as u8) })));
    }
    let _ = rest;
    Rectangle::new().width(w).height(h).child(Column::new(vec![
        Box::new(line),
        Box::new(Rectangle::new().width(1.0).height((h - line_h - bars_h).max(0.0))),
        Box::new(Rectangle::new().width(w).height(bars_h).child(Stack::new(cells))),
    ]))
}

// прогресс плеера в выбранном виде: волна или полоски (playerBars) / the player's progress in the chosen look: the wave or the
// bars (playerBars)
pub fn progress(w: f32, h: f32, frac: f32, playing: bool, played: Color, rest: Color) -> Rectangle {
    if crate::theme::setting_bool("playerBars", false) {
        bars(w, (h * 2.2).round(), frac, playing, played, rest)
    } else {
        wave(w, h, frac, playing, played, rest)
    }
}

pub fn wave(w: f32, h: f32, frac: f32, playing: bool, played: Color, rest: Color) -> Rectangle {
    let f = frac.clamp(0.0, 1.0);
    let mid = h / 2.0;
    // толщина, размах и длина волны растут с высотой — в развёрнутом плеере прогресс толстый, во всю колонку (рисунок неко);
    // при прежних высотах (14 и 18) всё как было / the thickness, swing and wavelength grow with the height: in the expanded
    // player the progress is thick, the whole column wide (neko's drawing); at the old heights (14 and 18) it's as before
    let thick = (h * 0.22).max(2.5);
    // на паузе волна выпрямляется, а при пуске снова поднимается — плавно, а не скачком (неко: «у анимации волны нет анимации
    // перехода из выключенного состояния во включённое») / on pause the wave straightens and on play it rises again, smoothly
    // rather than with a jump (neko: "the wave has no transition from off to on")
    let target = if playing { (h * 0.2).max(1.5) } else { 0.0 };
    // волна помнится по высоте, а не по ширине: ширина плеера меняется на ходу (очередь выезжает, окно тянется), и каждый новый
    // размер начинал волну заново во весь рост. Впервые показанная волна поднимается из прямой линии, как на Pixel (неко, 15.11:
    // «начинается спонтанно, а не плавно появляется из статичной линии») / the wave is remembered by height, not width: the
    // player's width changes on the go (the queue slides in, the window stretches) and every new size started the wave over at
    // full height. A wave shown for the first time rises out of a straight line, as on Pixel (neko, 15 Nov: "it starts suddenly
    // instead of smoothly rising out of a static line")
    let _ = w;
    let key = h.round() as u32;
    let amp = WAVE_AMP.with(|m| {
        let mut m = m.borrow_mut();
        // не рисовалась полсекунды (борд закрыт) — снова из прямой / not drawn for half a second (the board was closed): from a
        // straight line again
        let cur = m.get(&key).filter(|(_, t)| t.elapsed() < std::time::Duration::from_millis(500)).map(|(a, _)| *a).unwrap_or(0.0);
        let next = if crate::motion::reduced() || (target - cur).abs() < 0.05 { target } else { cur + (target - cur) * 0.12 };
        m.insert(key, (next, std::time::Instant::now()));
        next
    });
    if (target - amp).abs() >= 0.05 {
        amane::request_frame();
    }
    let wl = (h * 1.55).max(28.0);
    let phase = wave_phase(playing);
    let x_thumb = (w * f).clamp(thick, w - thick);
    let gap = thick * 1.6;
    let mut shapes: Vec<Box<dyn Shape>> = Vec::new();
    // оставшееся / what's left
    if x_thumb + gap < w - thick {
        shapes.push(Box::new(Path::new().move_to(x_thumb + gap, mid).line_to(w - thick * 2.4, mid).stroke(thick * 0.75, rest).cap(amane::Cap::Round)));
        shapes.push(Box::new(Path::new().arc(w - thick * 0.8, mid, thick * 0.55, 0.0, 360.0).close().fill(played)));
    }
    // пройденное волной / what's played, as a wave
    let end = (x_thumb - gap).max(0.0);
    if end > thick {
        let mut p = Path::new();
        let mut x = thick * 0.5;
        let mut first = true;
        while x <= end {
            let y = mid + amp * (std::f32::consts::TAU * x / wl - phase).sin();
            p = if first { p.move_to(x, y) } else { p.line_to(x, y) };
            first = false;
            x += 1.5;
        }
        shapes.push(Box::new(p.stroke(thick, played).cap(amane::Cap::Round)));
    }
    // ручка — вертикальная таблетка / the thumb: an upright pill
    let thumb = Path::new().move_to(x_thumb, mid - h * 0.42).line_to(x_thumb, mid + h * 0.42).stroke(thick * 1.1, played).cap(amane::Cap::Round);
    shapes.push(Box::new(thumb));
    Rectangle::new().width(w).height(h).child(Canvas::new().width(w).height(h).shapes(shapes))
}

// ─── формы дня / the day's forms ───
// Неко: «узоры должны быть разными, и с разным расположением», потом — таблица фигур Material 3 Expressive и какие из них
// брать: печеньки (6, 7, 9 и 12 сторон — четырёхсторонняя нет), веер, солнышко, очень солнечное, восьмилистный клевер, мягкий
// взрыв и цветок. Фигуры точные, из androidx (shapes.rs). Каждый день — своя, за неделю ни одна не повторяется; «сегодня»
// везде одной формы (виджет даты, точки недели, календарь борда). Все, кроме веера, можно срезать краем карточки — видна
// четверть или половина — и все они медленно крутятся вокруг своей оси (неко: «видимая четверть будет немного двигаться, что
// придаст виду живости»). Веер несимметричный: он стоит в углу целиком, дугой к середине, будто четверть фигуры, и не крутится.
// neko: "the patterns must be different, and placed differently", then a table of Material 3 Expressive shapes and which to
// take: the cookies (6, 7, 9 and 12 sides, not the four-sided one), the fan, sunny, very sunny, the 8-leaf clover, the soft
// burst and the flower. The shapes are exact, from androidx (shapes.rs). Each day its own, none repeating within a week;
// "today" is one form everywhere (the date widget, the week's dots, the dashboard calendar). All but the fan may be cut by the
// card's edge, showing a quarter or a half, and they all slowly turn about their axis (neko: "the visible quarter will move a
// little, which gives the look some life"). The fan isn't symmetric: it stands whole in a corner, arc towards the middle, as
// if a quarter of a shape, and doesn't turn.

pub use crate::shapes::M3 as Form;

const FORMS: [Form; 10] = [Form::Cookie6, Form::Cookie7, Form::Cookie9, Form::Cookie12, Form::Fan, Form::Sunny, Form::VerySunny,
    Form::Clover8, Form::SoftBurst, Form::Flower];

// можно ли срезать краем карточки: все, кроме веера (неко: «пусть и остальные фигуры режет»); веер стоит в углу целиком,
// будто четверть фигуры / may it be cut by the card's edge: all but the fan (neko: "let it cut the other shapes too"); the fan
// stands whole in a corner, as if a quarter of a shape
pub fn cuttable(form: Form) -> bool {
    form != Form::Fan
}

// крутится ли / does it turn
pub fn spins(form: Form) -> bool {
    form != Form::Fan
}

// номер дня (от начала эры) — зерно для формы и места / the day's number (from the start of the era): the seed for the form
// and the place
pub fn day_seed() -> u64 {
    use chrono::Datelike;
    chrono::Local::now().date_naive().num_days_from_ce() as u64
}

// перемешать зерно, чтобы соседние дни не давали соседние числа / mix the seed so neighbouring days don't give neighbouring numbers
pub fn mix(x: u64) -> u64 {
    let mut z = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3))
}

// форма сегодняшнего дня / today's form
pub fn today_form() -> Form {
    form_of_day(day_seed())
}

// перестановка вариантов по зерну / a shuffle of the options by a seed
fn shuffle(seed: u64) -> [usize; FORMS.len()] {
    let mut p = [0; FORMS.len()];
    for (i, v) in p.iter_mut().enumerate() {
        *v = i;
    }
    let mut r = mix(seed);
    for i in (1..p.len()).rev() {
        r = mix(r);
        p.swap(i, (r % (i as u64 + 1)) as usize);
    }
    p
}

// неделя — подряд идущие перестановки вариантов (вариантов больше семи — значит, одна, обрезанная); на стыке перестановок
// совпадение снимается обменом первых двух её элементов. Это зависит только от самой недели
// a week is shuffles of the options in a row (there are more than seven options, so one, cut short); a clash where two
// shuffles meet is removed by swapping that shuffle's first two. This depends on the week alone
fn week_raw(week: u64) -> [usize; 7] {
    let mut out = [0; 7];
    let mut len = 0;
    let mut block = 0u64;
    while len < 7 {
        let mut p = shuffle(week.wrapping_mul(16) ^ block ^ 0xf0f0);
        if len > 0 && p[0] == out[len - 1] {
            p.swap(0, 1);
        }
        for &v in p.iter().take(7 - len) {
            out[len] = v;
            len += 1;
        }
        block += 1;
    }
    out
}

// стык недель: если первый день совпал с последним днём прошлой недели, первые два дня меняются местами (последний день
// при этом не трогается, так что следующий стык считается так же)
// where two weeks meet: if the first day matches the last day of the week before, the first two days swap places (the last day
// stays put, so the next meeting is worked out the same way)
fn week_days(week: u64) -> [usize; 7] {
    let mut o = week_raw(week);
    if week > 0 && week_raw(week - 1)[6] == o[0] {
        o.swap(0, 1);
    }
    o
}

fn form_of_day(day: u64) -> Form {
    FORMS[week_days(day / 7)[(day % 7) as usize]]
}

thread_local! {
    // поворот цветка: накапливается, пока можно крутиться / the flower's turn: it adds up while turning is allowed
    static SPIN: std::cell::Cell<(Option<Instant>, f32)> = const { std::cell::Cell::new((None, 0.0)) };
}

// оборот за 15 секунд (неко: «в идеале примерно 10–20 секунд… человек должен видеть, что оно крутится, просто не сильно
// быстро»); раньше было три минуты — движения было не разглядеть / one turn in 15 seconds (neko: "ideally about 10–20
// seconds… you should see it turning, just not too fast"); it used to be three minutes, too slow to notice
const SPIN_DEG_PER_SEC: f32 = 24.0;

// поворот форм сейчас; moving — можно ли крутиться (нет окон, движение не урезано). Следующий кадр — от общих часов 30 кадров
// в секунду (cassette::tick): при 24° в секунду край большой формы за кадр сдвигается на пару пикселей, на 15 кадрах это
// уже дёргалось бы / the forms' turn now; moving says whether turning is allowed (no windows, motion not reduced). The next
// frame comes from the shared 30 fps clock (cassette::tick): at 24° a second a big form's edge moves a couple of pixels per
// frame, at 15 frames it would already stutter
pub fn spin(moving: bool) -> f32 {
    SPIN.with(|c| {
        let (last, mut a) = c.get();
        let now = Instant::now();
        let moving = moving && crate::motion::spins() && crate::theme::setting_bool("flowerSpin", true);
        if moving {
            if let Some(last) = last {
                a = (a + now.duration_since(last).as_secs_f32().min(0.1) * SPIN_DEG_PER_SEC) % 360.0;
            }
            crate::carrier::tick();
        }
        c.set((if moving { Some(now) } else { None }, a));
        a
    })
}

// форма радиусом r с центром (cx, cy), повёрнутая на turn; веер не крутится и вписан в квадрат 2r
// a form of radius r centred at (cx, cy), turned by turn; the fan doesn't turn and is fitted into a 2r square
pub fn form_shapes(form: Form, cx: f32, cy: f32, r: f32, turn: f32, fill: Color) -> Vec<Box<dyn Shape>> {
    let path = if spins(form) { crate::shapes::path(form, cx, cy, r, turn) } else { crate::shapes::path_in(form, cx - r, cy - r, 2.0 * r, 2.0 * r) };
    vec![Box::new(path.fill(fill))]
}

// форма дня диаметром d с надписью по центру / the day's form d across with a caption in the middle
pub fn form_with(d: f32, form: Form, turn: f32, fill: Color, child: impl Widget + 'static) -> Rectangle {
    let c = d / 2.0;
    Rectangle::new().width(d).height(d).child(amane::Stack::new(vec![
        Box::new(Canvas::new().width(d).height(d).shapes(form_shapes(form, c, c, c, turn, fill))) as Box<dyn Widget>,
        Box::new(Rectangle::new().width(d).height(d).align_child(Center, Center).child(child)),
    ]))
}

// группа кнопок плеера, как на рисунке неко (docs/dev/DESIGN.md, раздел 0, «побочные элементы»): «назад» и «вперёд» — с круглой
// внешней стороной и почти прямыми углами к середине, «пуск» — крупный скруглённый прямоугольник между ними (как связанные
// кнопки Material 3 Expressive). Цвета — по ролям Material 3 для тёмной темы (неко: «если умеешь лучше подбирать цвета —
// сделай лучше»): «пуск» — главное действие, поэтому самый заметный: заливка акцентом и тёмный значок (контраст ~9:1);
// боковые — тёмная тональная подложка (коробка акцента) со светлым значком (~8:1): видно, что это кнопки, но глаз идёт к
// «пуску». Бледный значок на светлой кнопке давал ~1.5:1 — для значков нужно хотя бы 3:1. h — высота «пуска», боковые — 0.79
// от неё. Одна на всех: стол, «Музыка», борд, экран блокировки.
// the player's button group, as in neko's drawing (docs/dev/DESIGN.md, section 0, "secondary elements"): "previous" and "next" with a
// round outer side and nearly square corners towards the middle, "play" a big rounded rectangle between them (like Material 3
// Expressive's connected buttons). The colours follow Material 3's dark-theme roles (neko: "if you can pick colours better, do
// it"): play is the main action, so the most visible: filled with the accent, a dark icon (~9:1 contrast); the side ones a
// dark tonal backing (the accent's box) with a light icon (~8:1): clearly buttons, but the eye goes to play. A pale icon on a
// light button gave ~1.5:1, and icons need at least 3:1. h is the play button's height, the side ones are 0.79 of it. One for
// everyone: the desktop, "Music", the dashboard, the lock screen.
#[allow(clippy::too_many_arguments)]
pub fn media_group(th: &crate::theme::Theme, hov: &crate::state::Hover, ids: [&'static str; 3], h: f32, playing: bool, enabled: bool,
                   actions: [fn(); 3]) -> Row {
    let side_h = (h * 0.79).round();
    media_row(th, hov, ids, h, ((side_h * 1.33).round(), (h * 2.0).round(), (h * 0.16).round()), playing, enabled, actions, None)
}

// та же группа, растянутая на ширину w — для развёрнутого плеера, где кнопки идут во всю колонку (неко: «плохо, когда есть
// один огромный элемент, остальные части маленькие»): «пуск» — чуть больше половины, боковые — по ~пятой части, как на его
// рисунке / the same group stretched to the width w, for the expanded player where the buttons run the whole column (neko:
// "it's bad when there's one huge element and the other parts are small"): play a bit over half, the side ones about a fifth
// each, as in his drawing
#[allow(clippy::too_many_arguments)]
pub fn media_group_w(th: &crate::theme::Theme, hov: &crate::state::Hover, ids: [&'static str; 3], h: f32, w: f32, playing: bool,
                     enabled: bool, actions: [fn(); 3], toggles: Option<&Toggles>) -> Row {
    let gap = (w * 0.035).max(h * 0.16).round();
    // переключатели забирают свои квадраты и зазоры, остальное делят кнопки / the toggles take their squares and gaps, the
    // buttons share the rest
    let taken = if toggles.is_some() { 2.0 * toggle_side(h) + 2.0 * (gap * 1.6).round() } else { 0.0 };
    let rest = (w - taken - 2.0 * gap).max(h * 3.0);
    let side_w = (rest * 0.22).round();
    media_row(th, hov, ids, h, (side_w, rest - 2.0 * side_w, gap), playing, enabled, actions, toggles)
}

// перемешивание и повтор — переключатели по краям группы (неко: «мы забыли про две очень важные кнопки… нет динамики, нет
// разных стилей в кнопках, это тупое ctrl+C & ctrl+V»). Поэтому они не копия соседей, а третий вид кнопок Material 3 —
// переключатель: самые маленькие (размеры растут к середине: переключатель → «назад/вперёд» → «пуск»), выключенные —
// прозрачный круг с тихим значком, включённые — пружиной перетекают в скруглённый квадрат третьим акцентом (коробка
// акцента 3), так что «включено» видно и по форме, и по цвету. Повтор одного трека — свой значок
// shuffle and repeat are toggles at the group's edges (neko: "we forgot two very important buttons… no dynamics, no
// different button styles, it's dumb ctrl+C & ctrl+V"). So they aren't copies of their neighbours but Material 3's third kind
// of button, a toggle: the smallest (sizes grow towards the middle: toggle → previous/next → play), off they're a clear
// circle with a quiet icon, on they spring into a rounded square in the third accent (accent box 3), so "on" shows by shape
// and by colour. Repeating one track has its own icon
pub struct Toggles {
    pub ids: [&'static str; 2],
    pub shuffle: bool,
    pub repeat: crate::mpd::Repeat,
    pub actions: [fn(); 2],
}

impl Toggles {
    // переключатели MPD с общими действиями; prefix — своё начало id у каждого места / the MPD toggles with the shared
    // actions; prefix is each place's own id start
    pub fn mpd(ids: [&'static str; 2]) -> Toggles {
        Toggles { ids, shuffle: crate::mpd::shuffle_on(), repeat: <crate::mpd::Mpd as amane::Service>::read().repeat,
                  actions: [crate::mpd::toggle_shuffle, crate::mpd::cycle_repeat] }
    }
}

// размер переключателя при высоте «пуска» h / the toggle's size for the play button's height h
fn toggle_side(h: f32) -> f32 {
    (h * 0.79 * 0.8).round()
}

// та же группа с переключателями по краям, своей ширины / the same group with the toggles at the edges, at its own width
#[allow(clippy::too_many_arguments)]
pub fn media_group_t(th: &crate::theme::Theme, hov: &crate::state::Hover, ids: [&'static str; 3], h: f32, playing: bool, enabled: bool,
                     actions: [fn(); 3], toggles: &Toggles) -> Row {
    let side_h = (h * 0.79).round();
    media_row(th, hov, ids, h, ((side_h * 1.33).round(), (h * 2.0).round(), (h * 0.16).round()), playing, enabled, actions, Some(toggles))
}

// группа посередине, переключатели — у самых краёв ширины w (узкий плеер по рисунку неко) / the group in the middle, the toggles
// at the very edges of the width w (the narrow player after neko's drawing)
#[allow(clippy::too_many_arguments)]
pub fn media_spread(th: &crate::theme::Theme, hov: &crate::state::Hover, ids: [&'static str; 3], h: f32, w: f32, playing: bool,
                    enabled: bool, actions: [fn(); 3], toggles: &Toggles) -> Row {
    let side = toggle_side(h);
    let glyph = if toggles.repeat == crate::mpd::Repeat::One { "repeat_one" } else { "repeat" };
    Row::new(vec![
        toggle(th, hov, toggles.ids[0], "shuffle", side, toggles.shuffle, toggles.actions[0]),
        Box::new(Rectangle::new().width(Parent).height(1.0)),
        Box::new(media_group(th, hov, ids, h, playing, enabled, actions)),
        Box::new(Rectangle::new().width(Parent).height(1.0)),
        toggle(th, hov, toggles.ids[1], glyph, side, toggles.repeat != crate::mpd::Repeat::Off, toggles.actions[1]),
    ]).width(w).align(Center)
}

// ширина группы с переключателями при высоте «пуска» h / the group's width with the toggles for the play height h
pub fn media_group_t_width(h: f32) -> f32 {
    let side_h = (h * 0.79).round();
    let g = (h * 0.16).round();
    2.0 * toggle_side(h) + 2.0 * (side_h * 1.33).round() + (h * 2.0).round() + 2.0 * g + 2.0 * (g * 1.6).round()
}

fn toggle(th: &crate::theme::Theme, hov: &crate::state::Hover, id: &'static str, glyph: &str, side: f32, on: bool, f: fn()) -> Box<dyn Widget> {
    let k = crate::motion::morph(id, on);
    let hot = hov.is(id);
    // круг → скруглённый квадрат (у пружины k чуть перелетает 1 — угол на миг острее) / circle → rounded square (the spring's
    // k overshoots 1 a little: the corner gets sharper for a moment)
    let radius = (side / 2.0 + (side * 0.28 - side / 2.0) * k).max(side * 0.18);
    let fill = if k > 0.02 {
        let b = th.box3;
        let a = (k.clamp(0.0, 1.0) * f32::from(b.3)) as u8;
        crate::theme::Rgba(b.0, b.1, b.2, a).c()
    } else if hot { th.card_hi.c() } else { Color::TRANSPARENT };
    let ink = if k > 0.5 { th.on_box3.c() } else if hot { th.text.c() } else { th.text_dim.c() };
    Box::new(crate::motion::pressable(Rectangle::new().width(side).height(side).radius(amane::Own(radius)).fill(fill)
        .cursor(amane::Pointer).align_child(Center, Center)
        .on_hover(move |inside| crate::state::Hover::set(id, inside))
        .on_click(move |_| f())
        .child(crate::ui::icon(glyph, side * 0.55, ink)), id))
}

// (ширина боковых, ширина «пуска», зазор) / (the side ones' width, play's width, the gap)
#[allow(clippy::too_many_arguments)]
fn media_row(th: &crate::theme::Theme, hov: &crate::state::Hover, ids: [&'static str; 3], h: f32, (side_w, play_w, gap): (f32, f32, f32),
             playing: bool, enabled: bool, actions: [fn(); 3], toggles: Option<&Toggles>) -> Row {
    use amane::Own;
    let side_h = (h * 0.79).round();
    let hot = |id: &'static str| hov.is(id) && enabled;
    // (подложка, значок): главная — акцент и тёмный значок, боковые — коробка акцента и светлый значок; под мышью чуть светлее
    // (backing, icon): the main one the accent with a dark icon, the side ones the accent's box with a light icon; a bit
    // lighter under the pointer
    let colors = |i: usize| -> (Color, Color) {
        if i == 1 {
            (if hot(ids[1]) { th.tone(0.86, 1.1) } else { th.accent.c() }, th.on_accent.c())
        } else {
            (if hot(ids[i]) { th.tone(0.33, 0.75) } else { th.box1.c() }, th.on_box1.c())
        }
    };
    let button = |i: usize, r: Rectangle, glyph: &str, size: f32| -> Box<dyn Widget> {
        let (id, f) = (ids[i], actions[i]);
        let (bg, ink) = colors(i);
        Box::new(crate::motion::pressable(r.fill(bg).opacity(if enabled { 1.0 } else { 0.4 }).cursor(amane::Pointer)
            .align_child(Center, Center)
            .on_hover(move |inside| crate::state::Hover::set(id, inside))
            .on_click(move |_| if enabled { f() })
            .child(crate::ui::icon(glyph, size, ink)), id))
    };
    let (round, square) = (Own(side_h / 2.0), Own((side_h * 0.22).round()));
    let prev = Rectangle::new().width(side_w).height(side_h)
        .radius_top_left(round).radius_bottom_left(round).radius_top_right(square).radius_bottom_right(square);
    let next = Rectangle::new().width(side_w).height(side_h)
        .radius_top_left(square).radius_bottom_left(square).radius_top_right(round).radius_bottom_right(round);
    let play = Rectangle::new().width(play_w).height(h).radius(Own((h * 0.27).round()));
    let group = Row::new(vec![
        button(0, prev, "skip_previous", side_h * 0.56),
        button(1, play, if playing { "pause" } else { "play_arrow" }, h * 0.6),
        button(2, next, "skip_next", side_h * 0.56),
    ]).gap(gap).align(Center);
    let Some(t) = toggles else {
        return group;
    };
    // переключатели — отдельная пара по краям, чуть дальше от группы, чем кнопки друг от друга
    // the toggles are a separate pair at the edges, a bit farther from the group than the buttons from each other
    let side = toggle_side(h);
    let glyph = if t.repeat == crate::mpd::Repeat::One { "repeat_one" } else { "repeat" };
    Row::new(vec![
        toggle(th, hov, t.ids[0], "shuffle", side, t.shuffle, t.actions[0]),
        Box::new(group),
        toggle(th, hov, t.ids[1], glyph, side, t.repeat != crate::mpd::Repeat::Off, t.actions[1]),
    ]).gap((gap * 1.6).round()).align(Center)
}

// история значения для графика: не чаще раза в секунду, последние n / a value's history for a graph: no more than once a
// second, the last n
pub fn history(key: &str, v: f32, n: usize) -> Vec<f32> {
    HIST.with(|h| {
        let mut h = h.borrow_mut();
        let e = h.entry(key.to_string()).or_insert_with(|| (Instant::now(), std::iter::repeat_n(v, 2).collect()));
        if e.0.elapsed().as_millis() >= 1000 {
            e.0 = Instant::now();
            e.1.push_back(v);
            while e.1.len() > n {
                e.1.pop_front();
            }
        }
        e.1.iter().copied().collect()
    })
}

// график-подложка: сглаженная линия и заливка под ней до низа; значения 0…1, последнее — у правого края
// a background graph: a smoothed line and a fill under it to the bottom; values 0…1, the latest at the right edge
pub fn area(values: &[f32], w: f32, h: f32, line: Color, fill: Color) -> Canvas {
    if values.len() < 2 {
        return Canvas::new().width(w).height(h);
    }
    let n = values.len() as f32 - 1.0;
    let pts: Vec<(f32, f32)> = values.iter().enumerate()
        .map(|(i, v)| (i as f32 * w / n, h - 1.5 - v.clamp(0.0, 1.0) * (h - 3.0))).collect();
    // сглаживание: кривые через середины отрезков / smoothing: curves through the segments' midpoints
    let mut l = Path::new().move_to(pts[0].0, pts[0].1);
    let mut a = Path::new().move_to(pts[0].0, h).line_to(pts[0].0, pts[0].1);
    for win in pts.windows(2) {
        let (p0, p1) = (win[0], win[1]);
        let m = ((p0.0 + p1.0) / 2.0, (p0.1 + p1.1) / 2.0);
        l = l.quad_to(p0.0, p0.1, m.0, m.1);
        a = a.quad_to(p0.0, p0.1, m.0, m.1);
    }
    let last = pts[pts.len() - 1];
    l = l.line_to(last.0, last.1);
    a = a.line_to(last.0, last.1).line_to(last.0, h).close();
    Canvas::new().width(w).height(h).shapes(vec![Box::new(a.fill(fill)), Box::new(l.stroke(1.6, line).cap(amane::Cap::Round))])
}

// большое число и маленькая единица на одной линии снизу / a big number and a small unit on one baseline
pub fn number(num: &str, unit: &str, size: f32, color: Color, unit_color: Color) -> Row {
    let big = crate::ui::clock(num.to_string(), size, color);
    let small_size = (size * 0.32).max(8.0);
    let mut parts: Vec<Box<dyn Widget>> = vec![Box::new(big)];
    if !unit.is_empty() {
        // единица опущена к линии цифр: снизу у цифр почти нет выносных / the unit sits on the digits' line: digits have
        // almost no descenders
        parts.push(Box::new(Rectangle::new().width(crate::ui::text_width(unit, small_size) + 2.0).height(crate::ui::fs(size) * 1.0)
            .align_child(amane::Start, amane::End)
            .padding(amane::Padding { top: 0.0, right: 0.0, bottom: crate::ui::fs(size) * 0.16, left: 2.0 })
            .child(crate::ui::label(unit.to_string(), small_size, unit_color).weight(amane::Weight::Bold))));
    }
    Row::new(parts).align(amane::End)
}

// точки недели: прошедшие — потише, сегодня — цветок дня, впереди — ещё тише (заполненные, как в примере неко)
// the week's dots: the past ones quieter, today the day's flower, the ones ahead quieter still (filled, as in neko's example)
pub fn week_dots(d: f32, today: usize, turn: f32, flower: Color, dim: Color) -> Row {
    let ahead = Color::rgba(dim.red(), dim.green(), dim.blue(), (f32::from(dim.alpha()) * 0.38) as u8);
    let dots: Vec<Box<dyn Widget>> = (0..7).map(|i| -> Box<dyn Widget> {
        if i == today {
            let big = d * 1.9;
            Box::new(Canvas::new().width(big).height(big).shapes(form_shapes(today_form(), big / 2.0, big / 2.0, big / 2.0, turn, flower)))
        } else {
            Box::new(Rectangle::new().width(d).height(d).radius(amane::Round).fill(if i < today { dim } else { ahead }))
        }
    }).collect();
    Row::new(dots).gap(d * 0.8).align(Center)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_form_two_days_running() {
        for d in 700_000..702_000u64 {
            assert_ne!(form_of_day(d), form_of_day(d + 1), "day {d}");
        }
    }

    // форм больше семи — за неделю ни одна не повторяется / there are more than seven forms, so none repeats within a week
    #[test]
    fn week_without_repeats() {
        for w in 100_000..100_300u64 {
            let mut v: Vec<usize> = week_days(w).to_vec();
            v.sort_unstable();
            v.dedup();
            assert_eq!(v.len(), 7, "week {w}");
        }
    }

    // резать можно всё, кроме веера, крутится всё, кроме веера / everything but the fan may be cut and turns
    #[test]
    fn cut_and_spin_rules() {
        assert!(cuttable(Form::Flower) && cuttable(Form::Sunny) && !cuttable(Form::Fan));
        assert!(FORMS.iter().filter(|f| !spins(**f)).count() == 1);
    }
}
