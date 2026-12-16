// блокнотик на рабочем столе (неко): нажал и пишешь. Разметка простая: **жирный**, __курсив__, `код`, «# », «## », «### » —
// заголовки, «- » — пункт, «[]» — галочка. Два вида (настройка виджета «вид»):
//   • «живой» — пишется прямо на столе, без режима правки стола: нажал — пишешь, как в обычном редакторе (см. «правка» ниже);
//   • «только чтение» — просто карточка с текстом; писать — в правке стола, в панели настроек виджета (там тот же редактор).
// Текст хранится в настройках виджета (`text`), строками
// a notepad on the desktop (neko): tap and write. The markup is simple: **bold**, __italic__, `code`, "# ", "## ", "### " are
// headings, "- " a bullet, "[]" a checkbox. Two kinds (the widget's "kind" option):
//   • "live": written right on the desktop with no desktop edit mode: tap and write, as in an ordinary editor (see "editing" below);
//   • "read only": just a card with text; writing happens in the desktop's edit mode, in the widget's options panel (the same
//     editor lives there).
// The text is kept in the widget's options (`text`), as lines

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use amane::{Center, Color, Column, Rectangle, Row, Shape, Size, Stack, Text, Widget};

use crate::l10n::t;
use crate::theme::Theme;

// ─── разбор / parsing ───

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Head(u8, String),
    Check(bool, String),
    Bullet(String),
    Para(String),
    Blank,
}

pub fn block(line: &str) -> Block {
    let l = line.trim_end();
    if l.trim().is_empty() {
        return Block::Blank;
    }
    for (p, n) in [("### ", 3), ("## ", 2), ("# ", 1)] {
        if let Some(rest) = l.strip_prefix(p) {
            return Block::Head(n, rest.to_string());
        }
    }
    for (p, on) in [("- [ ] ", false), ("- [x] ", true), ("- [X] ", true)] {
        if let Some(rest) = l.strip_prefix(p) {
            return Block::Check(on, rest.to_string());
        }
    }
    if l == "- [ ]" || l == "- [x]" {
        return Block::Check(l.ends_with("x]"), String::new());
    }
    for p in ["- ", "* "] {
        if let Some(rest) = l.strip_prefix(p) {
            return Block::Bullet(rest.to_string());
        }
    }
    Block::Para(l.to_string())
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct St {
    pub bold: bool,
    pub italic: bool,
    pub code: bool,
}

// строка → куски с начертанием. Метка без пары остаётся буквами; внутри `кода` прочие метки не действуют
// a line → pieces with their style. A marker without a pair stays as letters; inside `code` the other markers don't act
pub fn runs(s: &str) -> Vec<(String, St)> {
    let mut out: Vec<(String, St)> = Vec::new();
    let mut st = St::default();
    let mut cur = String::new();
    let mut i = 0;
    let push = |out: &mut Vec<(String, St)>, cur: &mut String, st: St| {
        if !cur.is_empty() {
            out.push((std::mem::take(cur), st));
        }
    };
    while i < s.len() {
        let rest = &s[i..];
        if rest.starts_with('`') && (st.code || rest[1..].contains('`')) {
            push(&mut out, &mut cur, st);
            st.code = !st.code;
            i += 1;
            continue;
        }
        if !st.code {
            let mut hit = false;
            for (m, bold) in [("**", true), ("__", false)] {
                let on = if bold { st.bold } else { st.italic };
                if rest.starts_with(m) && (on || rest[2..].contains(m)) {
                    push(&mut out, &mut cur, st);
                    if bold { st.bold = !st.bold } else { st.italic = !st.italic }
                    i += 2;
                    hit = true;
                    break;
                }
            }
            if hit {
                continue;
            }
        }
        let ch = rest.chars().next().unwrap_or(' ');
        cur.push(ch);
        i += ch.len_utf8();
    }
    push(&mut out, &mut cur, st);
    out
}

// ─── вид / the look ───
// Мерки — с макета неко (12.11, SVG): шаг строки 1.55 кегля, строки встык без зазоров (полосы подсветки смыкаются); галочка —
// круг 1.18 кегля с обводкой 0.15 кегля, текст после неё через 2.28 кегля; точка пункта 0.385 кегля, текст через 0.98 кегля;
// выполненная задача — сплошной круг и зачёркивание толщиной с обводку, на 0.27 кегля левее текста и на 0.3 правее
// The measures come from neko's mock-up (12 Nov, SVG): the line pitch is 1.55 of the type size, lines sit flush without gaps (the
// highlight bands meet); a checkbox is a 1.18 circle with a 0.15 stroke, its text starts 2.28 in; an item's dot is 0.385, its
// text starts 0.98 in; a done task is a solid circle and a strike as thick as the stroke, 0.27 left of the text and 0.3 past it

// галочки — фигуры M3 (как в Android): пустая — печенька-4 обводкой, выполненная — «солнечно» (восьмилучевая), ровно на
// кончике. Переход — по формуле неко (12.11): обводка заливается изнутри, из середины вырастает вторая печенька-4, повёрнутая
// на 45°, — вместе это восьмилепестковый цветок; потом из середины цветка вырастает «солнечно», а печеньки сжимаются внутрь
// него. Всё одного цвета, поэтому фигуры просто сливаются. Обратно — то же задом наперёд
// the checkboxes are M3 shapes (as on Android): open is a 4-cookie as an outline, done is "sunny" (eight rays), standing
// straight on a tip. The transition follows neko's formula (12 Nov): the outline fills in from inside and a second 4-cookie
// turned by 45° grows out of the middle, together an eight-lobed flower; then "sunny" grows out of the flower's middle while
// the cookies shrink into it. All in one colour, so the shapes simply merge. Unticking plays it backwards
const CHECK_MS: f32 = 460.0;

thread_local! {
    // (id виджета, строка) → (когда переключили, стало выполнено) / (widget id, line) → (when it was toggled, now done)
    static CHECK_ANIM: RefCell<HashMap<(String, usize), (std::time::Instant, bool)>> = RefCell::new(HashMap::new());
}

// запомнить переключение — для перехода / remember a toggle, for the transition
fn check_toggled(id: &str, line: usize, on: bool) {
    CHECK_ANIM.with_borrow_mut(|m| {
        m.retain(|_, (at, _)| at.elapsed().as_secs_f32() * 1000.0 < CHECK_MS);
        m.insert((id.to_string(), line), (std::time::Instant::now(), on));
    });
}

// ход перехода: 0 — пустая, 1 — выполнена; пока идёт — просит следующий кадр / the transition's progress: 0 open, 1 done;
// while it runs it asks for the next frame
fn check_progress(id: &str, line: usize, on: bool) -> f32 {
    // для снимков: PRISM_DEMO_CHECK=0.4 замораживает все галочки на этом ходе / for screenshots: PRISM_DEMO_CHECK=0.4 freezes
    // every checkbox at that progress
    static DEMO: std::sync::OnceLock<Option<f32>> = std::sync::OnceLock::new();
    if let Some(p) = *DEMO.get_or_init(|| std::env::var("PRISM_DEMO_CHECK").ok().and_then(|v| v.parse().ok())) {
        return p;
    }
    let done = if on { 1.0 } else { 0.0 };
    let Some((at, to)) = CHECK_ANIM.with_borrow(|m| m.get(&(id.to_string(), line)).copied()) else { return done };
    let k = at.elapsed().as_secs_f32() * 1000.0 / CHECK_MS;
    if k >= 1.0 || to != on {
        return done;
    }
    amane::request_frame();
    if on { k } else { 1.0 - k }
}

fn ease(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

// фигуры галочки при ходе p вокруг (cx, cy); r — радиус до кончиков, s — толщина обводки
// the checkbox's shapes at progress p about (cx, cy); r is the radius to the tips, s the outline's thickness
fn check_shapes(p: f32, cx: f32, cy: f32, r: f32, s: f32, ink: Color) -> Vec<Box<dyn amane::Shape>> {
    use crate::shapes::{path, M3};
    let mut out: Vec<Box<dyn amane::Shape>> = Vec::new();
    // первая половина: обводка заливается из середины — растут две печеньки-4 (прямая и повёрнутая на 45°), вместе цветок.
    // Вторая половина: «солнечно» вырастает из выемок цветка до полного размера, и только потом цветок сжимается внутрь него —
    // снаружи фигура не проседает (в первой версии печеньки сжимались вместе с ростом звезды, и середина перехода была мельче,
    // неко заметил)
    // the first half: the outline fills in from the middle as two 4-cookies grow (one straight, one turned by 45°), together a
    // flower. The second half: "sunny" grows from the flower's notches to full size, and only then the flower shrinks into it,
    // so the outer size never sags (in the first version the cookies shrank while the star grew, and the middle of the
    // transition was smaller, neko noticed)
    const SPLIT: f32 = 0.5;
    let p2 = (p - SPLIT) / (1.0 - SPLIT);
    if p < SPLIT {
        out.push(Box::new(path(M3::Cookie4, cx, cy, r - s / 2.0, 0.0).stroke(s, ink)));
    }
    let flower = if p < SPLIT { ease(p / SPLIT) } else { 1.0 - ease((p2 - 0.4) / 0.6) };
    if flower > 0.01 {
        out.push(Box::new(path(M3::Cookie4, cx, cy, r * flower, 0.0).fill(ink)));
        out.push(Box::new(path(M3::Cookie4, cx, cy, r * flower, 45.0).fill(ink)));
    }
    if p > SPLIT {
        let from = crate::shapes::inner(M3::Cookie4);
        out.push(Box::new(path(M3::Sunny, cx, cy, r * (from + (1.0 - from) * ease(p2 / 0.6)), 0.0).fill(ink)));
    }
    out
}

// шаг строки / the line pitch
fn pitch(size: f32) -> f32 {
    (crate::ui::fs(size) * 1.55).round()
}

// воздух под заголовком: на макете заголовок поднят на 0.38 шага строки / the room under a heading: the mock-up lifts the
// heading by 0.38 of the line pitch
fn head_room(base: f32) -> f32 {
    (pitch(base) * 0.38).round()
}

// зачёркивание выполненной задачи: (толщина, вылет слева, вылет справа) / a done task's strike: (thickness, left overhang, right
// overhang)
fn strike_geo(size: f32) -> (f32, f32, f32) {
    let f = crate::ui::fs(size);
    ((f * 0.153).max(1.5).round(), (f * 0.27).round(), (f * 0.3).round())
}

fn run_text(s: &str, st: St, size: f32, color: Color, head: bool) -> Text {
    // заголовки — ExtraBold (неко: «сделал его жирнее»): у переменного PrismFont оно есть / headings are ExtraBold (neko: "made
    // it bolder"): the variable PrismFont has it
    let weight = if head { amane::Weight::ExtraBold } else if st.bold || st.code { amane::Weight::Bold } else { crate::theme::base_weight() };
    let mut tx = Text::new(s.to_string()).size(crate::ui::fs(size)).color(color)
        .font(if st.code { crate::theme::MONO_FONT } else { crate::theme::font() })
        .weight(weight);
    if st.italic {
        tx = tx.italic();
    }
    tx
}

fn width_of(tx: &Text) -> f32 {
    match tx.width() {
        Size::Fixed(w) => w,
        Size::Parent => 0.0,
    }
}

// куски, разложенные по словам в строки шириной w; `код` — на подложке. Возвращает колонку и её высоту
// pieces laid out word by word into lines w wide; `code` sits on a backing. Returns the column and its height
fn flow(th: &Theme, pieces: &[(String, St)], size: f32, color: Color, head: bool, w: f32) -> (Column, f32, Vec<f32>) {
    let lh = pitch(size);
    let mut widths: Vec<f32> = vec![0.0];
    let mut lines: Vec<Vec<Box<dyn Widget>>> = vec![Vec::new()];
    let mut x = 0.0;
    for (text, st) in pieces {
        // слово вместе с пробелом после него / a word together with the space after it
        let mut words: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ch in text.chars() {
            cur.push(ch);
            if ch == ' ' {
                words.push(std::mem::take(&mut cur));
            }
        }
        if !cur.is_empty() {
            words.push(cur);
        }
        for word in words {
            let tx = run_text(&word, *st, size, color, head);
            let ww = width_of(&tx);
            if x > 0.0 && x + ww.min(w) > w + 0.5 && !word.trim().is_empty() {
                lines.push(Vec::new());
                widths.push(0.0);
                x = 0.0;
            }
            let piece: Box<dyn Widget> = if st.code {
                Box::new(Rectangle::new().width(ww + 2.0).height(lh).align_child(Center, Center)
                    .child(Rectangle::new().width(ww + 2.0).height(lh - 4.0).radius(4.0).fill(th.tonal()).align_child(Center, Center).child(tx)))
            } else {
                Box::new(Rectangle::new().width(ww).height(lh).align_child(amane::Start, Center).child(tx))
            };
            x += ww + if st.code { 2.0 } else { 0.0 };
            // ширина строки без хвостового пробела — по ней зачёркивание / the line's width without the trailing space, for the strike
            let inked = x - if word.ends_with(' ') { width_of(&run_text(" ", *st, size, color, head)) } else { 0.0 };
            if let Some(wl) = widths.last_mut() {
                *wl = inked.min(w);
            }
            if let Some(l) = lines.last_mut() {
                l.push(piece);
            }
        }
    }
    let n = lines.len();
    let rows: Vec<Box<dyn Widget>> = lines.into_iter().map(|l| Box::new(Rectangle::new().width(w).height(lh).clip().child(Row::new(l))) as Box<dyn Widget>).collect();
    (Column::new(rows), n as f32 * lh, widths)
}

// ─── правка / editing ───
// Записка правится целиком, как в обычном редакторе (неко, 12.11): пишешь через пробелы; выделяешь мышью (протянуть) или
// Shift со стрелками через сколько угодно строк и стираешь разом; Ctrl+A — всё. «[]» в начале строки сразу становится галочкой,
// Backspace сразу после неё стирает галочку, курсор остаётся в начале строки; «- » — пункт. Галочка — на одну строку, пункт
// продолжается на следующей. Enter делит строку (пустые строки — отступы). Закончить: Ctrl+S, Shift+Enter, Ctrl+Enter, Esc или
// уйти в другое окно. Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) — отмена и возврат, Ctrl+C / Ctrl+X / Ctrl+V — буфер обмена, Ctrl со
// стрелками — по словам, Ctrl+Home/End — в начало и конец. Пока правишь, разметка видна буквами (**, __, `), а пункты и галочки —
// значками.
// A note is edited as a whole, as in an ordinary editor (neko, 12 Nov): you write with spaces; you select with the mouse (drag)
// or Shift with the arrows across any number of lines and erase it at once; Ctrl+A is everything. "[]" at a line's start at once
// becomes a checkbox, Backspace right after it erases the checkbox and leaves the cursor at the line's start; "- " is an item. A
// checkbox is for one line, an item carries on to the next. Enter splits the line (empty lines are spacing). To finish: Ctrl+S,
// Shift+Enter, Ctrl+Enter, Esc or going to another window. Ctrl+Z / Ctrl+Y (Ctrl+Shift+Z) undo and redo, Ctrl+C / Ctrl+X / Ctrl+V
// are the clipboard, Ctrl with the arrows goes by words, Ctrl+Home/End to the start and the end. While editing, the markup shows
// as letters (**, __, `), items and checkboxes as marks.

// место в записке: строка и буква текста после метки / a place in the note: the line and the letter of the text after the marker
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub line: usize,
    pub col: usize,
}

const fn pos(line: usize, col: usize) -> Pos {
    Pos { line, col }
}

// метка строки, которая в правке рисуется значком, а не буквами / a line's marker, drawn as a mark rather than letters while editing
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark {
    None,
    Check(bool),
    Bullet,
}

// строка → (метка, текст после неё) / a line → (the marker, the text after it)
pub fn parts(line: &str) -> (Mark, String) {
    for (p, on) in [("- [ ] ", false), ("- [x] ", true), ("- [X] ", true)] {
        if let Some(rest) = line.strip_prefix(p) {
            return (Mark::Check(on), rest.to_string());
        }
    }
    if line == "- [ ]" || line == "- [x]" {
        return (Mark::Check(line.ends_with("x]")), String::new());
    }
    for p in ["- ", "* "] {
        if let Some(rest) = line.strip_prefix(p) {
            return (Mark::Bullet, rest.to_string());
        }
    }
    (Mark::None, line.to_string())
}

pub fn join(m: Mark, body: &str) -> String {
    match m {
        Mark::None => body.to_string(),
        Mark::Check(false) => format!("- [ ] {body}"),
        Mark::Check(true) => format!("- [x] {body}"),
        Mark::Bullet => format!("- {body}"),
    }
}

fn len(s: &str) -> usize {
    s.chars().count()
}

fn chars(s: &str, from: usize, to: usize) -> String {
    s.chars().skip(from).take(to.saturating_sub(from)).collect()
}

// ─── документ: чистые правки, без экрана (их проверяют тесты) / the document: pure edits, no screen (the tests check them) ───

#[derive(Clone, Debug, PartialEq)]
pub struct Doc {
    pub lines: Vec<String>,
}

impl Doc {
    pub fn new(text: &str) -> Self {
        let lines = if text.is_empty() { vec![String::new()] } else { text.split('\n').map(String::from).collect() };
        Self { lines }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    pub fn mark(&self, i: usize) -> Mark {
        self.lines.get(i).map(|l| parts(l).0).unwrap_or(Mark::None)
    }

    pub fn body(&self, i: usize) -> String {
        self.lines.get(i).map(|l| parts(l).1).unwrap_or_default()
    }

    fn set(&mut self, i: usize, m: Mark, body: &str) {
        if let Some(l) = self.lines.get_mut(i) {
            *l = join(m, body);
        }
    }

    pub fn clamp(&self, p: Pos) -> Pos {
        let line = p.line.min(self.lines.len().saturating_sub(1));
        pos(line, p.col.min(len(&self.body(line))))
    }

    pub fn end(&self) -> Pos {
        let last = self.lines.len().saturating_sub(1);
        pos(last, len(&self.body(last)))
    }

    // текст между a и b (a ≤ b); целые строки — с метками буквами / the text between a and b (a ≤ b); whole lines keep their markers as letters
    pub fn range_text(&self, a: Pos, b: Pos) -> String {
        if a.line == b.line {
            return chars(&self.body(a.line), a.col, b.col);
        }
        let mut out = Vec::new();
        let first = self.body(a.line);
        out.push(if a.col == 0 { join(self.mark(a.line), &first) } else { chars(&first, a.col, len(&first)) });
        for i in a.line + 1..b.line {
            out.push(self.lines[i].clone());
        }
        let last = self.body(b.line);
        let lm = if b.col > 0 { self.mark(b.line) } else { Mark::None };
        out.push(join(lm, &chars(&last, 0, b.col)));
        out.join("\n")
    }

    // стереть от a до b (a ≤ b); метка первой строки остаётся / erase from a to b (a ≤ b); the first line's marker stays
    pub fn delete(&mut self, a: Pos, b: Pos) -> Pos {
        if a == b {
            return a;
        }
        let (fm, fb) = (self.mark(a.line), self.body(a.line));
        let lb = self.body(b.line);
        let joined = format!("{}{}", chars(&fb, 0, a.col), chars(&lb, b.col, len(&lb)));
        self.set(a.line, fm, &joined);
        if b.line > a.line {
            self.lines.drain(a.line + 1..=b.line);
        }
        a
    }

    // вставить набранный текст (можно с переводами строк — вставка из буфера); «[]» и «- », набранные в начале простой строки,
    // становятся меткой / insert typed text (newlines allowed: a paste); "[]" and "- " typed at a plain line's start become a marker
    pub fn insert(&mut self, p: Pos, text: &str) -> Pos {
        let p = self.clamp(p);
        let (m, body) = (self.mark(p.line), self.body(p.line));
        let (before, after) = (chars(&body, 0, p.col), chars(&body, p.col, len(&body)));
        let pieces: Vec<&str> = text.split('\n').collect();
        if pieces.len() == 1 {
            let nb = format!("{before}{text}{after}");
            let col = p.col + len(text);
            if m == Mark::None {
                if let Some((m2, rest, used)) = typed_mark(&nb) {
                    // превращаем, только если курсор сразу за меткой — её только что набрали / turned only with the cursor right
                    // after the marker: it was just typed
                    if col == used {
                        self.set(p.line, m2, &rest);
                        return pos(p.line, 0);
                    }
                }
            }
            self.set(p.line, m, &nb);
            return pos(p.line, col);
        }
        self.set(p.line, m, &format!("{before}{}", pieces[0]));
        let mut at = p.line;
        for mid in &pieces[1..pieces.len() - 1] {
            at += 1;
            self.lines.insert(at, mid.to_string());
        }
        let last = pieces[pieces.len() - 1];
        at += 1;
        self.lines.insert(at, format!("{last}{after}"));
        let col = len(&self.body(at)).saturating_sub(len(&after));
        pos(at, col)
    }

    // Enter: разделить строку; пункт продолжается, галочка — нет; пустой пункт теряет метку
    // Enter: split the line; an item carries on, a checkbox doesn't; an empty item loses its marker
    pub fn enter(&mut self, p: Pos) -> Pos {
        let p = self.clamp(p);
        let (m, body) = (self.mark(p.line), self.body(p.line));
        if m == Mark::Bullet && body.trim().is_empty() {
            self.set(p.line, Mark::None, "");
            return pos(p.line, 0);
        }
        let (before, after) = (chars(&body, 0, p.col), chars(&body, p.col, len(&body)));
        self.set(p.line, m, &before);
        let next = if m == Mark::Bullet { Mark::Bullet } else { Mark::None };
        self.lines.insert(p.line + 1, join(next, &after));
        pos(p.line + 1, 0)
    }

    // Backspace: в начале строки с меткой — снять метку; без метки — склеить с предыдущей
    // Backspace: at the start of a line with a marker, take it off; with none, join with the line before
    pub fn backspace(&mut self, p: Pos) -> Pos {
        let p = self.clamp(p);
        if p.col > 0 {
            return self.delete(pos(p.line, p.col - 1), p);
        }
        let (m, body) = (self.mark(p.line), self.body(p.line));
        if m != Mark::None {
            self.set(p.line, Mark::None, &body);
            return p;
        }
        if p.line == 0 {
            return p;
        }
        let at = pos(p.line - 1, len(&self.body(p.line - 1)));
        self.delete(at, p)
    }

    // Delete: в конце строки подтянуть следующую (без её метки) / Delete: at a line's end, pull up the next one (without its marker)
    pub fn delete_fwd(&mut self, p: Pos) -> Pos {
        let p = self.clamp(p);
        let n = len(&self.body(p.line));
        if p.col < n {
            return self.delete(p, pos(p.line, p.col + 1));
        }
        if p.line + 1 >= self.lines.len() {
            return p;
        }
        let nb = self.body(p.line + 1);
        let (m, body) = (self.mark(p.line), self.body(p.line));
        self.set(p.line, m, &format!("{body}{nb}"));
        self.lines.remove(p.line + 1);
        p
    }

    pub fn toggle(&mut self, i: usize) {
        if let Mark::Check(on) = self.mark(i) {
            let b = self.body(i);
            self.set(i, Mark::Check(!on), &b);
        }
    }

    pub fn left(&self, p: Pos) -> Pos {
        if p.col > 0 { pos(p.line, p.col - 1) } else if p.line > 0 { pos(p.line - 1, len(&self.body(p.line - 1))) } else { p }
    }

    pub fn right(&self, p: Pos) -> Pos {
        let n = len(&self.body(p.line));
        if p.col < n { pos(p.line, p.col + 1) } else if p.line + 1 < self.lines.len() { pos(p.line + 1, 0) } else { p }
    }

    // к началу слова слева / to the start of the word on the left
    pub fn word_left(&self, p: Pos) -> Pos {
        if p.col == 0 {
            return self.left(p);
        }
        let cs: Vec<char> = self.body(p.line).chars().collect();
        let mut c = p.col;
        while c > 0 && !cs[c - 1].is_alphanumeric() {
            c -= 1;
        }
        while c > 0 && cs[c - 1].is_alphanumeric() {
            c -= 1;
        }
        pos(p.line, c)
    }

    // к концу слова справа / to the end of the word on the right
    pub fn word_right(&self, p: Pos) -> Pos {
        let cs: Vec<char> = self.body(p.line).chars().collect();
        if p.col >= cs.len() {
            return self.right(p);
        }
        let mut c = p.col;
        while c < cs.len() && !cs[c].is_alphanumeric() {
            c += 1;
        }
        while c < cs.len() && cs[c].is_alphanumeric() {
            c += 1;
        }
        pos(p.line, c)
    }
}

// «[]», «[ ]», «[x]», «- », «* » в начале: (метка, текст после неё, сколько букв заняла метка вместе с пробелом)
// "[]", "[ ]", "[x]", "- ", "* " at the start: (the marker, the text after it, how many letters the marker took with its space)
fn typed_mark(body: &str) -> Option<(Mark, String, usize)> {
    for (p, mark) in [("[]", Mark::Check(false)), ("[ ]", Mark::Check(false)), ("[x]", Mark::Check(true)), ("- ", Mark::Bullet), ("* ", Mark::Bullet)] {
        if let Some(rest) = body.strip_prefix(p) {
            let (rest, sp) = match rest.strip_prefix(' ') {
                Some(r) => (r, 1),
                None => (rest, 0),
            };
            return Some((mark, rest.to_string(), len(p) + sp));
        }
    }
    None
}

// ─── состояние правки / the editing state ───

struct Ed {
    key: String,
    id: String,
    cur: Pos,
    anchor: Option<Pos>,
    // по какому x идти стрелками вверх-вниз / which x the up and down arrows keep to
    goal: Option<f32>,
    // докрутить, чтобы курсор был виден / scroll so the cursor shows
    follow: bool,
    // когда начали: первые полсекунды уход клавиатуры не считается (фокус на стол ещё только переходит)
    // when it began: for the first half second the keyboard leaving doesn't count (the focus is only now moving to the desktop)
    since: std::time::Instant,
    dragging: bool,
    // клавиатура уже была у стола во время этой правки: только её уход и заканчивает правку (до прихода — нечему уходить)
    // the keyboard has been on the desktop during this editing: only its leaving ends editing (before it arrives there's nothing
    // to leave)
    had_keyboard: bool,
}

// одна видимая строка правки: из какой строки записки, какие буквы, где стоит и где каждая буква
// one visible row while editing: which note line, which letters, where it stands and where each letter is
#[derive(Clone)]
struct RowGeo {
    line: usize,
    c0: usize,
    c1: usize,
    x0: f32,
    y: f32,
    h: f32,
    // x букв c0..=c1 от x0 / the x of letters c0..=c1 from x0
    xs: Vec<f32>,
    // отступ метки (галочка — щёлкается) / the marker's indent (a checkbox clicks)
    indent: f32,
}

thread_local! {
    static ED: RefCell<Option<Ed>> = const { RefCell::new(None) };
    // раскладка правки по ключу записки / the editing layout per note key
    static GEO: RefCell<HashMap<String, Vec<RowGeo>>> = RefCell::new(HashMap::new());
    // прокрутка записок / the notes' scroll
    static SCROLL: RefCell<HashMap<String, f32>> = RefCell::new(HashMap::new());
    // история правок по виджетам / the edit history per widget
    static HIST: RefCell<HashMap<String, Hist>> = RefCell::new(HashMap::new());
    // ширины начал строк (дорого мерить каждый кадр) / the widths of line beginnings (costly to measure every frame)
    static ADV: RefCell<HashMap<(String, i32, bool), Vec<f32>>> = RefCell::new(HashMap::new());
    // перетаскивание было по записке — щелчок после него не считать / the drag was on the note: the click after it doesn't count
    static DRAGGED: Cell<bool> = const { Cell::new(false) };
}

struct Hist {
    snaps: Vec<(String, Pos)>,
    pos: usize,
    last: std::time::Instant,
    typing: bool,
}

fn id_of(key: &str) -> String {
    key.strip_suffix("@opt").unwrap_or(key).to_string()
}

fn current(id: &str) -> Doc {
    Doc::new(&crate::desk::opt_text(id, "text"))
}

fn editing(key: &str) -> bool {
    ED.with_borrow(|e| e.as_ref().is_some_and(|e| e.key == key))
}

// начать править записку key с курсором p / start editing note key with the cursor at p
fn start(key: &str, p: Pos) {
    let id = id_of(key);
    let doc = current(&id);
    let p = doc.clamp(p);
    seed(&id, &doc.text(), p);
    amane::unfocus_text();
    ED.with_borrow_mut(|e| {
        *e = Some(Ed { key: key.to_string(), id, cur: p, anchor: None, goal: None, follow: true, since: std::time::Instant::now(), dragging: false, had_keyboard: false });
    });
    crate::desk::poke();
}

pub fn stop() {
    let id = ED.with_borrow_mut(|e| e.take().map(|e| e.id));
    if let Some(id) = id {
        crate::desk::flush_soon(&id);
    }
    crate::desk::poke();
}

// ─── история / history ───

fn seed(id: &str, text: &str, p: Pos) {
    HIST.with_borrow_mut(|h| {
        let fresh = h.get(id).is_none_or(|x| x.snaps.get(x.pos).is_none_or(|s| s.0 != text));
        if fresh {
            h.insert(id.to_string(), Hist { snaps: vec![(text.to_string(), p)], pos: 0, last: std::time::Instant::now(), typing: false });
        }
    });
}

// сохранить и запомнить шаг; набор подряд (паузы меньше 0.8 с) — один шаг, Enter и метки — отдельные
// save and remember the step; typing in a row (pauses under 0.8 s) is one step, Enter and markers are steps of their own
fn commit(id: &str, doc: &Doc, p: Pos, typing: bool) {
    let text = doc.text();
    crate::desk::set_opt_soon(id, "text", serde_json::json!(text));
    HIST.with_borrow_mut(|h| {
        let Some(x) = h.get_mut(id) else { return };
        x.snaps.truncate(x.pos + 1);
        let merge = typing && x.typing && x.pos > 0 && x.last.elapsed() < std::time::Duration::from_millis(800);
        if merge {
            x.snaps[x.pos] = (text, p);
        } else {
            x.snaps.push((text, p));
            x.pos += 1;
        }
        x.last = std::time::Instant::now();
        x.typing = typing;
    });
}

// шаг по истории; Some((текст, курсор)) / a step through the history; Some((text, cursor))
fn travel(id: &str, back: bool) -> Option<(String, Pos)> {
    HIST.with_borrow_mut(|h| {
        let x = h.get_mut(id)?;
        x.typing = false;
        if back {
            let p = x.snaps.get(x.pos)?.1;
            x.pos = x.pos.checked_sub(1)?;
            Some((x.snaps[x.pos].0.clone(), p))
        } else {
            if x.pos + 1 >= x.snaps.len() {
                return None;
            }
            x.pos += 1;
            Some(x.snaps[x.pos].clone())
        }
    })
}

// ─── клавиши / keys ───

fn copy(text: &str) {
    if !text.is_empty() {
        crate::sys::spawn(&["wl-copy", "--", text]);
    }
}

fn paste() -> String {
    crate::sys::run(&["timeout", "1", "wl-paste", "-n", "-t", "text/plain"]).out.replace("\r\n", "\n").replace('\r', "\n")
}

// клавиши, пока правится записка (приходят окну стола: полей ввода в правке нет); true — клавиша съедена
// keys while a note is edited (they reach the desktop's window: there are no text inputs while editing); true means the key was eaten
pub fn on_key(k: amane::Key) -> bool {
    use amane::Key;
    let Some((key, id, mut cur, anchor0, goal)) = ED.with_borrow(|e| e.as_ref().map(|e| (e.key.clone(), e.id.clone(), e.cur, e.anchor, e.goal))) else {
        return false;
    };
    let chord = amane::last_chord().unwrap_or_default();
    let (ctrl, shift) = (chord.ctrl, chord.shift);
    // клавиша пришла — клавиатура у стола / a key arrived: the keyboard is on the desktop
    ED.with_borrow_mut(|e| {
        if let Some(e) = e {
            e.had_keyboard = true;
        }
    });
    let mut doc = current(&id);
    cur = doc.clamp(cur);
    let sel = anchor0.map(|a| doc.clamp(a)).filter(|a| *a != cur).map(|a| if a < cur { (a, cur) } else { (cur, a) });
    let mut anchor = anchor0;
    let mut keep_goal = false;
    // правка текста: (новый курсор, это набор букв) / a text edit: (the new cursor, whether it's typing)
    let mut edit: Option<(Pos, bool)> = None;
    let cut = |doc: &mut Doc| sel.map(|(a, b)| doc.delete(a, b));
    match k {
        Key::Escape => {
            stop();
            return true;
        }
        Key::Enter if ctrl || shift => {
            stop();
            return true;
        }
        Key::Enter => {
            let p = cut(&mut doc).unwrap_or(cur);
            edit = Some((doc.enter(p), false));
        }
        Key::Character(c) if !ctrl => {
            let p = cut(&mut doc).unwrap_or(cur);
            edit = Some((doc.insert(p, &c.to_string()), sel.is_none()));
        }
        Key::Space if !ctrl => {
            let p = cut(&mut doc).unwrap_or(cur);
            edit = Some((doc.insert(p, " "), sel.is_none()));
        }
        Key::Tab => {
            let p = cut(&mut doc).unwrap_or(cur);
            edit = Some((doc.insert(p, "    "), true));
        }
        Key::Backspace => {
            edit = Some(match cut(&mut doc) {
                Some(p) => (p, false),
                None if ctrl => {
                    let a = doc.word_left(cur);
                    (doc.delete(a, cur), false)
                }
                None => (doc.backspace(cur), true),
            });
        }
        Key::Delete => {
            edit = Some(match cut(&mut doc) {
                Some(p) => (p, false),
                None if ctrl => {
                    let b = doc.word_right(cur);
                    (doc.delete(cur, b), false)
                }
                None => (doc.delete_fwd(cur), true),
            });
        }
        Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End => {
            if shift && anchor.is_none() {
                anchor = Some(cur);
            }
            let next = match k {
                // без Shift выделение схлопывается к своему краю / without Shift the selection collapses to its edge
                Key::Left if !shift && sel.is_some() => (sel.map(|s| s.0).unwrap_or(cur), None),
                Key::Right if !shift && sel.is_some() => (sel.map(|s| s.1).unwrap_or(cur), None),
                Key::Left if ctrl => (doc.word_left(cur), None),
                Key::Right if ctrl => (doc.word_right(cur), None),
                Key::Left => (doc.left(cur), None),
                Key::Right => (doc.right(cur), None),
                Key::Home if ctrl => (pos(0, 0), None),
                Key::End if ctrl => (doc.end(), None),
                Key::Home => row_edge(&key, cur, true),
                Key::End => row_edge(&key, cur, false),
                _ => {
                    keep_goal = true;
                    vertical(&key, &doc, cur, goal, k == Key::Up)
                }
            };
            cur = next.0;
            if !shift {
                anchor = None;
            }
            ED.with_borrow_mut(|e| {
                if let Some(e) = e {
                    e.cur = cur;
                    e.anchor = anchor;
                    e.goal = if keep_goal { next.1 } else { None };
                    e.follow = true;
                }
            });
            crate::desk::poke();
            return true;
        }
        Key::Other if ctrl => match chord.key.to_lowercase().as_str() {
            "s" => {
                stop();
                return true;
            }
            "a" => {
                ED.with_borrow_mut(|e| {
                    if let Some(e) = e {
                        e.anchor = Some(pos(0, 0));
                        e.cur = doc.end();
                    }
                });
                crate::desk::poke();
                return true;
            }
            "c" | "x" => {
                if let Some((a, b)) = sel {
                    copy(&doc.range_text(a, b));
                    if chord.key.eq_ignore_ascii_case("x") {
                        edit = Some((doc.delete(a, b), false));
                    }
                }
                if edit.is_none() {
                    return true;
                }
            }
            "v" => {
                let text = paste();
                if text.is_empty() {
                    return true;
                }
                let p = cut(&mut doc).unwrap_or(cur);
                edit = Some((doc.insert(p, &text), false));
            }
            "z" | "y" => {
                let back = chord.key.eq_ignore_ascii_case("z") && !shift;
                if let Some((text, p)) = travel(&id, back) {
                    crate::desk::set_opt_soon(&id, "text", serde_json::json!(text));
                    let d = Doc::new(&text);
                    let p = d.clamp(p);
                    ED.with_borrow_mut(|e| {
                        if let Some(e) = e {
                            e.cur = p;
                            e.anchor = None;
                            e.follow = true;
                        }
                    });
                    crate::desk::poke();
                }
                return true;
            }
            _ => return false,
        },
        _ => return matches!(k, Key::Character(_) | Key::Space),
    }
    if let Some((p, typing)) = edit {
        let p = doc.clamp(p);
        commit(&id, &doc, p, typing);
        ED.with_borrow_mut(|e| {
            if let Some(e) = e {
                e.cur = p;
                e.anchor = None;
                e.goal = None;
                e.follow = true;
            }
        });
        crate::desk::poke();
    }
    true
}

fn geo(key: &str) -> Vec<RowGeo> {
    GEO.with_borrow(|g| g.get(key).cloned().unwrap_or_default())
}

// видимая строка, где стоит курсор / the visible row the cursor is on
fn row_of(rows: &[RowGeo], p: Pos) -> Option<usize> {
    let mine: Vec<usize> = (0..rows.len()).filter(|&r| rows[r].line == p.line).collect();
    mine.iter().copied().find(|&r| p.col >= rows[r].c0 && p.col < rows[r].c1).or_else(|| mine.last().copied())
}

fn row_edge(key: &str, p: Pos, home: bool) -> (Pos, Option<f32>) {
    let rows = geo(key);
    match row_of(&rows, p) {
        Some(r) => (pos(p.line, if home { rows[r].c0 } else { rows[r].c1 }), None),
        None => (p, None),
    }
}

// буква видимой строки r, ближайшая к x / row r's letter closest to x
fn col_at(row: &RowGeo, x: f32) -> usize {
    let x = x - row.x0;
    let mut best = row.c0;
    let mut dist = f32::MAX;
    for (k, xx) in row.xs.iter().enumerate() {
        let d = (xx - x).abs();
        if d < dist {
            dist = d;
            best = row.c0 + k;
        }
    }
    best
}

fn vertical(key: &str, doc: &Doc, p: Pos, goal: Option<f32>, up: bool) -> (Pos, Option<f32>) {
    let rows = geo(key);
    let Some(r) = row_of(&rows, p) else {
        let line = if up { p.line.saturating_sub(1) } else { (p.line + 1).min(doc.lines.len() - 1) };
        return (doc.clamp(pos(line, p.col)), None);
    };
    let x = goal.unwrap_or_else(|| rows[r].x0 + rows[r].xs.get(p.col.saturating_sub(rows[r].c0)).copied().unwrap_or(0.0));
    let target = if up { r.checked_sub(1) } else { Some(r + 1).filter(|t| *t < rows.len()) };
    match target {
        Some(t) => (pos(rows[t].line, col_at(&rows[t], x)), Some(x)),
        None if up => (pos(0, 0), Some(x)),
        None => (doc.end(), Some(x)),
    }
}

// место под указателем (x, y от верха текста) / the place under the pointer (x, y from the text's top)
fn hit(rows: &[RowGeo], x: f32, y: f32) -> Option<(Pos, usize)> {
    if rows.is_empty() {
        return None;
    }
    let r = rows.iter().position(|row| y < row.y + row.h).unwrap_or(rows.len() - 1);
    Some((pos(rows[r].line, col_at(&rows[r], x)), r))
}

// ─── записка / the note ───

pub struct Note<'a> {
    pub th: &'a Theme,
    // ключ правки: id виджета (+ «@opt» для редактора в панели настроек) / the edit key: the widget id (+ "@opt" for the options
    // panel's editor)
    pub key: String,
    // id виджета — куда сохранять / the widget id, where to save
    pub id: String,
    pub text: String,
    pub w: f32,
    pub h: f32,
    // можно писать и щёлкать галочки / writing and ticking are allowed
    pub live: bool,
    pub size: f32,
    // подсвечивать строку с курсором (настройка виджета) / highlight the cursor's line (the widget's option)
    pub highlight: bool,
    // отступ карточки вокруг записки: полосы подсветки и выделения тянутся через него до краёв карточки (рисунок неко)
    // the card's padding around the note: the highlight and selection bands stretch across it to the card's edges (neko's drawing)
    pub bleed: f32,
}

fn save_text(id: &str, text: &str) {
    crate::desk::set_opt(id, "text", serde_json::json!(text));
}

// значок пункта и галочки (одинаковый в правке и без неё, чтобы строка не прыгала): (значок, его ширина)
// the item's and the checkbox's mark (the same with and without editing so the line doesn't jump): (the mark, its width)
// p — ход перехода галочки (0 — пустая, 1 — выполнена) / p is the checkbox transition's progress (0 open, 1 done)
fn mark_widget(th: &Theme, m: Mark, size: f32, p: f32) -> Option<(Rectangle, f32)> {
    let lh = pitch(size);
    let f = crate::ui::fs(size);
    let ink = th.text.c();
    match m {
        Mark::None => None,
        Mark::Bullet => {
            let indent = (f * 0.98).round();
            let dot = (f * 0.385).round();
            Some((Rectangle::new().width(indent).height(lh).align_child(amane::Start, Center)
                .child(Rectangle::new().width(dot).height(dot).radius(amane::Own(dot / 2.0)).fill(ink)), indent))
        }
        Mark::Check(_) => {
            // место с макета: центр в 0.377 шага от края текста, текст через 1.47 шага; фигура чуть выступает влево (оптическое
            // выравнивание), поэтому холст начинается левее на ov
            // the place from the mock-up: the centre is 0.377 of the pitch from the text's edge, the text starts 1.47 in; the
            // shape sticks out a little to the left (optical alignment), so the canvas starts ov further left
            let indent = (lh * 1.47).round();
            let ov = (lh * 0.12).round();
            let (stroke, _, _) = strike_geo(size);
            let (cx, cy) = (ov + lh * 0.377, lh / 2.0);
            let canvas = amane::Canvas::new().width(indent + ov).height(lh).shapes(check_shapes(p, cx, cy, (lh * 0.45).round(), stroke, ink));
            Some((Rectangle::new().width(indent).height(lh).child(Rectangle::new().width(indent + ov).height(lh).translate(-ov, 0.0).child(canvas)), indent))
        }
    }
}

// размер строки: заголовки крупнее / a line's size: headings are bigger
fn line_size(raw: &str, base: f32) -> (f32, bool) {
    match block(raw) {
        // заголовок на макете неко — в 1.35 раза крупнее текста / the heading in neko's mock-up is 1.35 times the text
        Block::Head(1, _) => (base * 1.35, true),
        Block::Head(2, _) => (base * 1.2, true),
        Block::Head(_, _) => (base * 1.1, true),
        _ => (base, false),
    }
}

// x начала каждой буквы строки и её конца (len + 1 чисел); меряем «строка + |» минус «|»: хвостовые пробелы тоже в счёт
// the x of every letter's start and of the end (len + 1 numbers); measured as "line + |" minus "|", so trailing spaces count too
fn advances(s: &str, size: f32, bold: bool) -> Vec<f32> {
    let k = (s.to_string(), (size * 10.0) as i32, bold);
    if let Some(v) = ADV.with_borrow(|a| a.get(&k).cloned()) {
        return v;
    }
    let st = St { bold, ..St::default() };
    let w = |t: &str| width_of(&run_text(t, st, size, Color::BLACK, false));
    let bar = w("|");
    let cs: Vec<char> = s.chars().collect();
    let mut out = vec![0.0];
    let mut acc = String::new();
    for c in &cs {
        acc.push(*c);
        out.push((w(&format!("{acc}|")) - bar).max(0.0));
    }
    ADV.with_borrow_mut(|a| {
        if a.len() > 400 {
            a.clear();
        }
        a.insert(k, out.clone());
    });
    out
}

// разбить строку на видимые по словам: (c0, c1) / split a line into visible rows by words: (c0, c1)
fn wrap(body: &str, xs: &[f32], avail: f32) -> Vec<(usize, usize)> {
    let cs: Vec<char> = body.chars().collect();
    let n = cs.len();
    let mut rows = Vec::new();
    let mut start = 0;
    while start < n {
        let mut end = start;
        let mut last_space = None;
        while end < n && (xs[end + 1] - xs[start] <= avail || end == start) {
            if cs[end] == ' ' {
                last_space = Some(end + 1);
            }
            end += 1;
        }
        if end < n {
            if let Some(sp) = last_space.filter(|sp| *sp > start) {
                end = sp;
            }
        }
        rows.push((start, end));
        start = end;
    }
    if rows.is_empty() {
        rows.push((0, 0));
    }
    rows
}

// записка в правке: сырой текст, метки значками, выделение полосами и пилюлями, курсор
// a note being edited: raw text, markers as marks, the selection as bands and pills, the cursor
fn edit_view(n: &Note) -> Rectangle {
    let th = n.th;
    let doc = Doc::new(&n.text);
    let (cur, anchor, follow) = ED.with_borrow(|e| e.as_ref().map(|e| (e.cur, e.anchor, e.follow)).unwrap_or_default());
    let cur = doc.clamp(cur);
    let sel = anchor.map(|a| doc.clamp(a)).filter(|a| *a != cur).map(|a| if a < cur { (a, cur) } else { (cur, a) });
    // bx — отступ карточки слева: всё сдвинуто на него, полосы идут от 0 до полной ширины / bx is the card's left padding: everything
    // is shifted by it, the bands run from 0 to the full width
    let bx = n.bleed;
    let full = n.w + 2.0 * bx;
    let mut rows: Vec<RowGeo> = Vec::new();
    let mut texts: Vec<Box<dyn Widget>> = Vec::new();
    let mut y = 0.0;
    // зачёркивания выполненных задач поверх текста / the strikes of done tasks, over the text
    let mut strikes: Vec<Box<dyn Widget>> = Vec::new();
    for (i, raw) in doc.lines.iter().enumerate() {
        let (m, body) = parts(raw);
        let (size, head) = line_size(raw, n.size);
        let lh = pitch(size);
        let p = check_progress(&n.id, i, matches!(m, Mark::Check(true)));
        let (mw, indent) = match mark_widget(th, m, size, p) {
            Some((w, ind)) => (Some(w), ind),
            None => (None, 0.0),
        };
        let xs = advances(&body, size, head);
        let avail = (n.w - indent - 4.0).max(20.0);
        let parts_rows = wrap(&body, &xs, avail);
        let done = matches!(m, Mark::Check(true));
        let ink = if done { th.text.a(0.53) } else if head { th.accent.c() } else { th.text.c() };
        if let Some(mw) = mw {
            texts.push(Box::new(Rectangle::new().width(indent).height(lh).translate(bx, y).child(mw)));
        }
        for (c0, c1) in parts_rows {
            let piece: String = chars(&body, c0, c1);
            let tx = run_text(&piece, St { bold: head, ..St::default() }, size, ink, head);
            texts.push(Box::new(Rectangle::new().width(avail + 4.0).height(lh).translate(bx + indent, y).align_child(amane::Start, Center).child(tx)));
            let xs_row: Vec<f32> = (c0..=c1).map(|c| xs[c] - xs[c0]).collect();
            let inked = chars(&body, c0, c1).trim_end().chars().count();
            if done && inked > 0 {
                let (th_, l, r) = strike_geo(size);
                let wdt = xs_row.get(inked).copied().unwrap_or(0.0);
                strikes.push(Box::new(Rectangle::new().width(wdt + l + r).height(th_).translate(bx + indent - l, y + ((lh - th_) / 2.0).round())
                    .radius(amane::Own(th_ / 2.0)).fill(th.text.c())));
            }
            rows.push(RowGeo { line: i, c0, c1, x0: indent, y, h: lh, xs: xs_row, indent });
            y += lh;
        }
        if head {
            y += head_room(n.size);
        }
    }
    let total = y;
    GEO.with_borrow_mut(|g| {
        g.insert(n.key.clone(), rows.clone());
    });
    let mut under: Vec<Box<dyn Widget>> = Vec::new();
    let f = crate::ui::fs(n.size);
    // подсветка строки с курсором — прямоугольная полоса от края до края карточки, акцент 26 % (макет неко)
    // the cursor line's highlight: a square band from edge to edge of the card, the accent at 26 % (neko's mock-up)
    if n.highlight && sel.is_none() {
        for r in rows.iter().filter(|r| r.line == cur.line) {
            under.push(Box::new(Rectangle::new().width(full).height(r.h).translate(0.0, r.y).fill(th.accent.a(0.26))));
        }
    }
    if let Some((a, b)) = sel {
        // у каждой выделенной строки — своя полоса вполовину слабее, под выделенными буквами — пилюли (сглаженные прямоугольники);
        // пустая выделенная строка — узкая палочка. Связок между строками нет (макет неко)
        // every selected row has its own band at half strength, pills (smoothed rectangles) sit under the selected letters; an empty
        // selected row is a narrow stick. No links between rows (neko's mock-up)
        let band = th.accent.a(0.13);
        let pill = th.accent.a(0.31);
        let pad = (f * 0.09).round().max(2.0);
        let ph = (f * 0.9).round();
        let pr = (f * 0.245).round();
        let stick = (f * 0.12).round().max(2.0);
        for r in &rows {
            let rs = pos(r.line, r.c0);
            let re = pos(r.line, r.c1);
            if re < a || rs > b || (b.line == r.line && b.col < r.c0) {
                continue;
            }
            // строка, где выделение только начинается на самом конце, не считается / a row where the selection only starts at
            // its very end doesn't count
            if re == a && r.c1 > r.c0 {
                continue;
            }
            let s = if a.line == r.line && a.col > r.c0 { a.col } else { r.c0 };
            let e = if b.line == r.line && b.col < r.c1 { b.col } else { r.c1 };
            let sx = r.x0 + r.xs.get(s.saturating_sub(r.c0)).copied().unwrap_or(0.0);
            let ex = r.x0 + r.xs.get(e.saturating_sub(r.c0)).copied().unwrap_or(0.0);
            under.push(Box::new(Rectangle::new().width(full).height(r.h).translate(0.0, r.y).fill(band)));
            let py = r.y + ((r.h - ph) / 2.0).round();
            if ex - sx < 1.0 {
                under.push(Box::new(Rectangle::new().width(stick).height(ph).translate(bx + sx - pad, py).radius(amane::Own(stick / 2.0)).fill(pill)));
            } else {
                under.push(Box::new(Rectangle::new().width(ex - sx + 2.0 * pad).height(ph).translate(bx + sx - pad, py).radius(amane::Own(pr)).fill(pill)));
            }
        }
    }
    let mut over: Vec<Box<dyn Widget>> = Vec::new();
    if let Some(r) = row_of(&rows, cur) {
        let row = &rows[r];
        let cx = row.x0 + row.xs.get(cur.col.saturating_sub(row.c0)).copied().unwrap_or(0.0);
        // курсор — пока нет выделения (на макете выделение без курсора) / the caret, while there's no selection (the mock-up
        // shows a selection without one)
        if sel.is_none() {
            let ch = (f * 0.9).round().min(row.h);
            over.push(Box::new(Rectangle::new().width(2.0).height(ch).translate((bx + cx).round() - 1.0, row.y + ((row.h - ch) / 2.0).round())
                .radius(amane::Own(1.0)).fill(th.accent.c())));
        }
        // докрутить до курсора / scroll to the cursor
        if follow {
            let over_h = (total - n.h).max(0.0);
            SCROLL.with_borrow_mut(|s| {
                let off = s.entry(n.key.clone()).or_insert(0.0);
                if row.y < *off {
                    *off = row.y;
                } else if row.y + row.h > *off + n.h {
                    *off = row.y + row.h - n.h;
                }
                *off = off.clamp(0.0, over_h);
            });
            ED.with_borrow_mut(|e| {
                if let Some(e) = e {
                    e.follow = false;
                }
            });
        }
    }
    let content_h = total.max(n.h);
    let mut layers = under;
    layers.extend(texts);
    layers.extend(strikes);
    layers.extend(over);
    let over_h = (total - n.h).max(0.0);
    let off = SCROLL.with_borrow(|s| s.get(&n.key).copied().unwrap_or(0.0)).clamp(0.0, over_h);
    let (key1, key2, key3, id1) = (n.key.clone(), n.key.clone(), n.key.clone(), n.id.clone());
    Rectangle::new().width(full).height(n.h).translate(-bx, 0.0).clip().cursor(amane::Cursor::Text)
        // нажатие ставит курсор, протягивание выделяет; нажатие на галочку — переключает её
        // a press places the cursor, a drag selects; a press on a checkbox toggles it
        .on_drag(move |p| {
            let rows = geo(&key1);
            let off = SCROLL.with_borrow(|s| s.get(&key1).copied().unwrap_or(0.0));
            let Some((at, r)) = hit(&rows, p.x - bx, p.y + off) else { return };
            let first = ED.with_borrow(|e| e.as_ref().is_some_and(|e| !e.dragging));
            if first {
                let row = &rows[r];
                if p.x - bx < row.indent && row.c0 == 0 {
                    let mut doc = current(&id1);
                    if let Mark::Check(_) = doc.mark(row.line) {
                        doc.toggle(row.line);
                        check_toggled(&id1, row.line, matches!(doc.mark(row.line), Mark::Check(true)));
                        commit(&id1, &doc, at, false);
                    }
                }
            }
            ED.with_borrow_mut(|e| {
                if let Some(e) = e {
                    if !e.dragging {
                        e.dragging = true;
                        e.anchor = Some(at);
                    }
                    e.cur = at;
                    e.goal = None;
                }
            });
            DRAGGED.with(|d| d.set(true));
            crate::desk::poke();
        })
        .on_release(move || {
            ED.with_borrow_mut(|e| {
                if let Some(e) = e {
                    e.dragging = false;
                    if e.anchor == Some(e.cur) {
                        e.anchor = None;
                    }
                }
            });
            let _ = &key2;
            crate::desk::poke();
        })
        .on_scroll(move |s| {
            if over_h <= 0.0 {
                return;
            }
            SCROLL.with_borrow_mut(|m| {
                let v = m.entry(key3.clone()).or_insert(0.0);
                *v = (*v - s.y * 24.0).clamp(0.0, over_h);
            });
            crate::desk::poke();
        })
        .child(Rectangle::new().width(full).height(content_h).translate(0.0, -off.round()).child(Stack::new(layers)))
}

pub fn view(n: Note) -> Rectangle {
    let th = n.th;
    // правка кончилась сама: клавиатура ушла со стола (щёлкнули в другое окно) / editing ended by itself: the keyboard left the
    // desktop (a click into another window)
    if editing(&n.key) {
        let here = amane::keyboard_window() == Some("prismshell-widgets");
        let (settled, had) = ED.with_borrow_mut(|e| match e {
            Some(e) => {
                e.had_keyboard |= here;
                (e.since.elapsed() > std::time::Duration::from_millis(600), e.had_keyboard)
            }
            None => (false, false),
        });
        if settled && had && !here {
            // во время вида стол прочитан — писать в него нельзя (это ловушка взаимной блокировки), поэтому только забываем
            // правку, а файл пишет фоновый поток / the desktop is read during the view, so writing to it is off limits (a deadlock
            // trap): only the editing is forgotten, and a background thread writes the file
            ED.with_borrow_mut(|e| *e = None);
            crate::sys::bg(|| crate::desk::flush_soon(""));
        } else if !settled {
            amane::request_frame();
        }
    }
    if n.live && editing(&n.key) {
        return edit_view(&n);
    }
    let lines: Vec<String> = if n.text.is_empty() { Vec::new() } else { n.text.split('\n').map(String::from).collect() };
    let mut col: Vec<Box<dyn Widget>> = Vec::new();
    let mut total = 0.0;
    for (i, raw) in lines.iter().enumerate() {
        let b = block(raw);
        let (size, head) = line_size(raw, n.size);
        let tap = |r: Rectangle| -> Rectangle {
            if !n.live {
                return r;
            }
            let key = n.key.clone();
            r.cursor(amane::Cursor::Text).on_click(move |_| start(&key, pos(i, usize::MAX)))
        };
        let (row, h): (Box<dyn Widget>, f32) = match b {
            Block::Blank => {
                let h = pitch(n.size);
                (Box::new(tap(Rectangle::new().width(n.w).height(h))), h)
            }
            Block::Head(_, s) | Block::Para(s) => {
                let color = if head { th.accent.c() } else { th.text.c() };
                let (c, h, _) = flow(th, &runs(&s), size, color, head, n.w);
                (Box::new(tap(Rectangle::new().width(n.w).height(h).child(c))), h)
            }
            Block::Bullet(s) | Block::Check(_, s) => {
                let (m, _) = parts(raw);
                let on = matches!(m, Mark::Check(true));
                let (mw, indent) = mark_widget(th, m, size, check_progress(&n.id, i, on)).unwrap_or((Rectangle::new().width(0.0).height(1.0), 0.0));
                let ink = if on { th.text.a(0.53) } else { th.text.c() };
                let (c, h, widths) = flow(th, &runs(&s), size, ink, false, n.w - indent);
                let mw = if n.live && matches!(m, Mark::Check(_)) {
                    let id = n.id.clone();
                    mw.cursor(amane::Pointer).on_click(move |_| {
                        let mut d = current(&id);
                        d.toggle(i);
                        check_toggled(&id, i, matches!(d.mark(i), Mark::Check(true)));
                        save_text(&id, &d.text());
                    })
                } else {
                    mw
                };
                let text = tap(Rectangle::new().width(n.w - indent).height(h).child(c));
                let row: Box<dyn Widget> = Box::new(Row::new(vec![Box::new(mw) as Box<dyn Widget>, Box::new(text)]));
                let mut layers = vec![row];
                // выполненная задача зачёркнута поверх каждой её строки / a done task is struck through over each of its lines
                if on {
                    let (th_, l, r) = strike_geo(size);
                    let lh = pitch(size);
                    for (k, wl) in widths.iter().enumerate().filter(|(_, wl)| **wl > 0.0) {
                        layers.push(Box::new(Rectangle::new().width(wl + l + r).height(th_)
                            .translate(indent - l, k as f32 * lh + ((lh - th_) / 2.0).round()).radius(amane::Own(th_ / 2.0)).fill(th.text.c())));
                    }
                }
                (Box::new(Rectangle::new().width(n.w).height(h).child(Stack::new(layers))), h)
            }
        };
        col.push(row);
        total += h;
        if head {
            let room = head_room(n.size);
            col.push(Box::new(crate::ui::gap(1.0, room)));
            total += room;
        }
    }
    if lines.is_empty() {
        let hint = if n.live { t("нажми и пиши") } else { t("пусто — напиши в правке стола") };
        let h = (crate::ui::fs(n.size) * 1.4).round();
        col.push(Box::new(Rectangle::new().width(n.w).height(h).align_child(amane::Start, Center)
            .child(crate::ui::label(hint, n.size, th.text_dim.c()))));
        total += h;
    }
    // ниже текста — пустое место: нажал — правка с курсором в самом конце / below the text is empty room: tap it to edit with
    // the cursor at the very end
    let rest = (n.h - total).max(0.0);
    let key = n.key.clone();
    let count = lines.len();
    let mut room = Rectangle::new().width(n.w).height(rest.max(1.0));
    if n.live {
        room = room.cursor(amane::Cursor::Text).on_click(move |_| start(&key, pos(count.saturating_sub(1), usize::MAX)));
    }
    col.push(Box::new(room));
    // прокрутка, если не влезает / scrolling when it doesn't fit
    let over = (total - n.h).max(0.0);
    let off = SCROLL.with_borrow(|s| s.get(&n.key).copied().unwrap_or(0.0)).clamp(0.0, over);
    let key2 = n.key.clone();
    // карточка шире текста на поля (bleed): так печенька может выступить за край текста и не обрежется
    // the card is wider than the text by the margins (bleed), so the cookie can stick out past the text's edge uncut
    let bx = n.bleed;
    Rectangle::new().width(n.w + 2.0 * bx).height(n.h).translate(-bx, 0.0).clip()
        .on_scroll(move |s| {
            if over <= 0.0 {
                return;
            }
            SCROLL.with_borrow_mut(|m| {
                let v = m.entry(key2.clone()).or_insert(0.0);
                *v = (*v - s.y * 24.0).clamp(0.0, over);
            });
            crate::desk::poke();
        })
        .child(Rectangle::new().width(n.w).height(total.max(n.h)).translate(bx, -off.round()).child(Column::new(col)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Doc {
        Doc::new(s)
    }

    #[test]
    fn blocks_are_read() {
        assert_eq!(block("### план"), Block::Head(3, "план".into()));
        assert_eq!(block("- [x] чай"), Block::Check(true, "чай".into()));
        assert_eq!(block("- [ ] "), Block::Check(false, String::new()));
        assert_eq!(block("- хлеб"), Block::Bullet("хлеб".into()));
        assert_eq!(block("   "), Block::Blank);
        assert_eq!(block("просто"), Block::Para("просто".into()));
    }

    #[test]
    fn inline_styles() {
        let r = runs("a **жир** и __кур__ `к**од`");
        assert_eq!(r, vec![
            ("a ".into(), St::default()),
            ("жир".into(), St { bold: true, ..St::default() }),
            (" и ".into(), St::default()),
            ("кур".into(), St { italic: true, ..St::default() }),
            (" ".into(), St::default()),
            ("к**од".into(), St { code: true, ..St::default() }),
        ]);
        assert_eq!(runs("2**3"), vec![("2**3".into(), St::default())]);
    }

    #[test]
    fn typing_makes_marks() {
        // «[]» в начале — галочка, курсор в начале текста / "[]" at the start is a checkbox, the cursor at the text's start
        let mut x = d("");
        let p = x.insert(pos(0, 0), "[");
        let p = x.insert(p, "]");
        assert_eq!((x.text(), p), ("- [ ] ".to_string(), pos(0, 0)));
        let p = x.insert(p, "купить чай");
        assert_eq!((x.text(), p), ("- [ ] купить чай".to_string(), pos(0, 10)));
        // Backspace сразу после галочки — галочки нет, курсор в начале / Backspace right after the checkbox: it's gone
        let mut y = d("- [ ] ");
        assert_eq!((y.backspace(pos(0, 0)), y.text()), (pos(0, 0), String::new()));
        // «[]» посреди строки — просто буквы / "[]" mid-line is just letters
        let mut z = d("а");
        z.insert(pos(0, 1), "[]");
        assert_eq!(z.text(), "а[]");
    }

    #[test]
    fn enter_splits_and_carries() {
        let mut x = d("привет мир");
        assert_eq!(x.enter(pos(0, 6)), pos(1, 0));
        assert_eq!(x.lines, vec!["привет".to_string(), " мир".to_string()]);
        // пустые строки — отступы / empty lines are spacing
        let mut e = d("");
        e.enter(pos(0, 0));
        assert_eq!(e.lines, vec![String::new(), String::new()]);
        // галочка не продолжается, пункт — да; пустой пункт теряет метку / a checkbox doesn't carry on, an item does; an empty item
        // loses its marker
        let mut c = d("- [x] чай");
        c.enter(pos(0, 3));
        assert_eq!(c.lines, vec!["- [x] чай".to_string(), String::new()]);
        let mut b = d("- хлеб");
        let p = b.enter(pos(0, 4));
        assert_eq!(b.lines, vec!["- хлеб".to_string(), "- ".to_string()]);
        b.enter(p);
        assert_eq!(b.lines, vec!["- хлеб".to_string(), String::new()]);
    }

    #[test]
    fn selections_span_lines() {
        // стереть выделение через строки разом / erase a selection across lines at once
        let mut x = d("# план\n- [ ] раз\n- [ ] два\nтри");
        let p = x.delete(pos(1, 2), pos(3, 1));
        assert_eq!((x.text(), p), ("# план\n- [ ] рари".to_string(), pos(1, 2)));
        // текст выделения: целые строки — с метками / the selection's text: whole lines keep their markers
        let y = d("а\n- [x] б\nв");
        assert_eq!(y.range_text(pos(0, 0), pos(2, 1)), "а\n- [x] б\nв");
        // вставка нескольких строк / pasting several lines
        let mut z = d("ab");
        let p = z.insert(pos(0, 1), "1\n- [ ] 2\n3");
        assert_eq!((z.text(), p), ("a1\n- [ ] 2\n3b".to_string(), pos(2, 1)));
    }

    #[test]
    fn joining_and_words() {
        let mut x = d("- [ ] раз\nдва");
        assert_eq!(x.backspace(pos(1, 0)), pos(0, 3));
        assert_eq!(x.text(), "- [ ] раздва");
        let mut y = d("раз\n- два");
        assert_eq!(y.delete_fwd(pos(0, 3)), pos(0, 3));
        assert_eq!(y.text(), "раздва");
        let w = d("один два  три");
        assert_eq!(w.word_left(pos(0, 13)), pos(0, 10));
        assert_eq!(w.word_right(pos(0, 4)), pos(0, 8));
        let mut t = d("- [ ] x");
        t.toggle(0);
        assert_eq!(t.text(), "- [x] x");
    }

    #[test]
    fn wrapping_breaks_at_spaces() {
        let xs: Vec<f32> = (0..=11).map(|i| i as f32 * 10.0).collect();
        assert_eq!(wrap("один два тр", &xs, 55.0), vec![(0, 5), (5, 9), (9, 11)]);
        assert_eq!(wrap("", &[0.0], 60.0), vec![(0, 0)]);
    }
}
