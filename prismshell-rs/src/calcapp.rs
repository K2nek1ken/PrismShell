// калькулятор (Super+R; ipc calc) — окошко по канону вместо тоста «ещё не переехало» (неко, 15.12: «буфер и калькулятор
// сильнее всего выделяются»). Слева табло (выражение и живой ответ) и клавиатура M3E, справа история. Печатать можно сразу:
// Enter — посчитать, ответ встаёт в строку и уходит в историю; щелчок по записи истории — подставить её ответ; ПКМ —
// скопировать. Разбор — тот же, что у виджета (calc.rs)
// the calculator (Super+R; ipc calc): a window after the canon instead of the "not moved yet" toast (neko, 15 Dec: "the
// clipboard and the calculator stand out the most"). On the left the display (the expression and a live answer) and an M3E
// keypad, on the right the history. Typing works at once: Enter evaluates, the answer takes the line and goes to the history;
// a click on a history entry puts its answer in; right-click copies it. The parser is the widget's one (calc.rs)

use amane::{
    Center, Color, Column, Key, Keyboard, Layer, LayerWindow, Padding, Parent, Pointer, Rectangle, Row, Service, Shadow,
    TextInput, Widget, children,
};

use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const INPUT: &str = "calc-app";
const W: f32 = 780.0;
const H: f32 = 560.0;
const PAD: f32 = 22.0;
const LEFT_W: f32 = 404.0;
const HEAD_H: f32 = 40.0;
const DISPLAY_H: f32 = 128.0;
const KEY_GAP: f32 = 8.0;
const HIST_MAX: usize = 60;

fn hist_file() -> std::path::PathBuf {
    crate::theme::config_dir().join("calc-history.json")
}

pub fn load_history() -> Vec<(String, String)> {
    std::fs::read_to_string(hist_file()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_history(h: &[(String, String)]) {
    let _ = std::fs::write(hist_file(), serde_json::to_string(h).unwrap_or_default());
}

pub fn toggle() {
    let mut ui = Ui::write();
    let open = !ui.calc;
    ui.close_all();
    if open {
        ui.calc = true;
        crate::motion::go(&mut ui.calc_k, 1.0);
        if ui.calc_hist.is_empty() {
            ui.calc_hist = load_history();
        }
    }
}

fn close() {
    let mut ui = Ui::write();
    ui.calc = false;
    crate::motion::go(&mut ui.calc_k, 0.0);
}

// посчитать строку: ответ встаёт на её место, пара уходит в историю (свежее сверху, без повтора подряд)
// evaluate the line: the answer takes its place, the pair goes to the history (newest on top, no repeat in a row)
fn submit() {
    let src = TextInput::text(INPUT);
    let Some(v) = crate::calc::eval(&src) else { return };
    let ans = crate::calc::fmt(v);
    if src.trim() == ans {
        return;
    }
    let mut ui = Ui::write();
    let pair = (pretty(&src), ans.clone());
    if ui.calc_hist.first() != Some(&pair) {
        ui.calc_hist.insert(0, pair);
        ui.calc_hist.truncate(HIST_MAX);
        save_history(&ui.calc_hist);
    }
    ui.calc_fresh = true;
    drop(ui);
    TextInput::set_text(INPUT, &ans);
}

// знаки как на клавишах: * → ×, / → ÷, - → − / the signs as on the keys
fn pretty(s: &str) -> String {
    s.trim().chars().map(|c| match c { '*' => '×', '/' => '÷', '-' => '−', c => c }).collect::<String>().replace("sqrt", "√").replace("pi", "π")
}

// длинное выражение — с конца, начало под «…» / a long expression from its end, the start under "…"
fn tail(s: &str, max: usize) -> String {
    let n = s.chars().count();
    if n <= max { s.to_string() } else { format!("…{}", s.chars().skip(n - max + 1).collect::<String>()) }
}

// нажатие клавиши табло / a keypad press
fn press(k: &'static str) {
    let cur = TextInput::text(INPUT);
    // сразу после ответа цифра начинает новое выражение, знак — продолжает ответ / right after an answer a digit starts a new
    // expression, an operator carries on from the answer
    let fresh = std::mem::take(&mut Ui::write().calc_fresh);
    let starts_new = fresh && k.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '(' || c == ',' || c == 'π' || c == '√');
    let base = if starts_new { String::new() } else { cur };
    let next = match k {
        "C" => String::new(),
        "⌫" => {
            let mut s = base;
            s.pop();
            s
        }
        "=" => {
            submit();
            return;
        }
        "√" => format!("{base}sqrt("),
        "π" => format!("{base}pi"),
        other => format!("{base}{other}"),
    };
    TextInput::set_text(INPUT, &next);
    Ui::write().calc_tick += 1;
}

#[derive(Clone, Copy, PartialEq)]
enum Tone {
    Digit,
    Op,
    Fun,
    Eq,
}

fn tone(k: &str) -> Tone {
    match k {
        "=" => Tone::Eq,
        "÷" | "×" | "−" | "+" => Tone::Op,
        k if k.chars().all(|c| c.is_ascii_digit()) || k == "," => Tone::Digit,
        _ => Tone::Fun,
    }
}

const KEYS: [[&str; 5]; 5] = [
    ["C", "⌫", "(", ")", "÷"],
    ["√", "7", "8", "9", "×"],
    ["^", "4", "5", "6", "−"],
    ["π", "1", "2", "3", "+"],
    ["%", "0", ",", "=", ""],
];

// клавиша M3E: нажатая — скругляется сильнее и вспыхивает / an M3E key: pressed, it rounds more and flashes
fn key(th: &Theme, hov: &Hover, k: &'static str, w: f32, h: f32) -> Rectangle {
    let id = crate::ui::id(format!("calc-key-{k}"));
    let lit = crate::motion::morph_soft(crate::ui::id(format!("calc-key-{k}-lit")), hov.is(id)).clamp(0.0, 1.0);
    let tn = tone(k);
    let (fill, ink) = match tn {
        Tone::Eq => (th.accent.c(), th.on_accent.c()),
        Tone::Op => (crate::parts::mix_color(th.surface.c(), th.accent.c(), 0.26), th.accent.c()),
        Tone::Digit => (th.tonal_hi(), th.text.c()),
        Tone::Fun => (th.surface.c(), th.text_dim.c()),
    };
    let fill = crate::parts::mix_color(fill, if tn == Tone::Eq { th.frame.c() } else { th.text.c() }, 0.08 * lit);
    let r = (h * (0.3 + 0.2 * lit)).round();
    let face: Box<dyn Widget> = match k {
        "⌫" => Box::new(icon("backspace", 20.0, ink)),
        _ => Box::new(crate::ui::heading(k, if tn == Tone::Digit || tn == Tone::Eq { 22.0 } else { 19.0 }, ink)),
    };
    crate::motion::pressable(Rectangle::new().width(w).height(h).radius(crate::parts::own(r)).fill(fill).cursor(Pointer)
        .align_child(Center, Center)
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |_| press(k))
        .child(face), id)
}

fn on_key(k: Key) {
    if k == Key::Escape {
        if crate::menu::esc_first() {
            return;
        }
        close();
    }
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let ui = Ui::read();
    let hov = Hover::read();
    let k = ui.calc_k.value();
    if !(ui.calc || k > 0.01) {
        return crate::popup::idle("prismshell-calc");
    }
    let sz = crate::parts::Sz::of(H);
    let src = TextInput::text(INPUT);

    // ── шапка / the header ──
    let header = Row::new(children![
        crate::ui::heading(t("Калькулятор"), 26.0, th.text.c()),
        gap(Parent, 1.0),
    ]).align(Center).width(LEFT_W).height(HEAD_H);

    // ── табло: выражение и живой ответ / the display: the expression and a live answer ──
    // ответ, пока печатаешь; число само по себе ответа не просит, недописанное — «…» / the answer as you type; a bare number
    // asks for none, an unfinished line gets "…"
    let value = crate::calc::eval(&src).map(crate::calc::fmt);
    let live = value.clone().filter(|a| a.as_str() != src.trim().replace(',', "."));
    let hint = match (&live, &value, src.trim().is_empty()) {
        (Some(a), _, _) => format!("= {a}"),
        (None, Some(_), _) | (None, None, true) => String::new(),
        (None, None, false) => t("…").to_string(),
    };
    let input = TextInput::new(INPUT).size(crate::ui::fs(30.0)).focused().color(th.text.c()).placeholder("0")
        .font(crate::theme::head_font())
        .on_change(|text| {
            // после ответа набранная цифра начинает новое выражение, знак — продолжает (как у клавиш) / after an answer a
            // typed digit starts a new expression, an operator carries on (as with the keys)
            let fresh = std::mem::take(&mut Ui::write().calc_fresh);
            let ans = Ui::read().calc_hist.first().map(|h| h.1.clone()).unwrap_or_default();
            if fresh && !ans.is_empty() && text.len() > ans.len() && text.starts_with(&ans) {
                let rest = &text[ans.len()..];
                if rest.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '(' || c == ' ') {
                    TextInput::set_text(INPUT, rest.trim_start());
                }
            }
            Ui::write().calc_tick += 1;
        })
        .on_submit(|_| submit());
    let display = Rectangle::new().width(LEFT_W).height(DISPLAY_H).radius(sz.tile_r() + 4.0).fill(th.surface.c())
        .padding(Padding { top: 16.0, right: 22.0, bottom: 14.0, left: 22.0 })
        .child(Column::new(children![
            Rectangle::new().width(Parent).height(56.0).align_child(amane::Start, Center).clip().child(input),
            gap(1.0, 6.0),
            Rectangle::new().width(Parent).height(32.0).align_child(amane::End, Center)
                .child(crate::ui::heading(hint, 24.0, if live.is_some() { th.accent.c() } else { th.text_dim.c() })),
        ]));

    // ── клавиатура / the keypad ──
    let pad_h = H - 2.0 * PAD - HEAD_H - 14.0 - DISPLAY_H - 14.0;
    let kw = ((LEFT_W - 4.0 * KEY_GAP) / 5.0).floor();
    let kh = ((pad_h - 4.0 * KEY_GAP) / 5.0).floor();
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    for (ri, row) in KEYS.iter().enumerate() {
        let mut keys: Vec<Box<dyn Widget>> = Vec::new();
        for k in row.iter().copied().filter(|k| !k.is_empty()) {
            // «=» в нижнем ряду — на две клетки / "=" in the bottom row takes two cells
            let w = if k == "=" && ri == 4 { kw * 2.0 + KEY_GAP } else { kw };
            keys.push(Box::new(key(&th, &hov, k, w, kh)));
        }
        rows.push(Box::new(Row::new(keys).gap(KEY_GAP).height(kh)));
    }
    let keypad = Column::new(rows).gap(KEY_GAP);

    let left = Column::new(children![header, gap(1.0, 14.0), display, gap(1.0, 14.0), keypad]).width(LEFT_W);

    // ── история / the history ──
    let rw = W - 2.0 * PAD - LEFT_W - 18.0;
    let rh = H - 2.0 * PAD;
    let mut hl: Vec<Box<dyn Widget>> = Vec::new();
    let mut head_r: Vec<Box<dyn Widget>> = Vec::new();
    if !ui.calc_hist.is_empty() {
        let (b, _) = crate::parts::tonal_btn(&th, &hov, sz, "calc-hist-clear", "bin", t("очистить"), || {
            let mut ui = Ui::write();
            ui.calc_hist.clear();
            save_history(&[]);
        });
        head_r.push(Box::new(b));
    }
    hl.push(Box::new(Row::new(children![
        label(t("История"), 15.0, th.text.c()).weight(amane::Weight::Bold),
        gap(Parent, 1.0),
        Row::new(head_r).align(Center),
    ]).align(Center).width(Parent).height(HEAD_H)));
    hl.push(Box::new(gap(1.0, 8.0)));
    let inner_w = rw - 32.0;
    if ui.calc_hist.is_empty() {
        hl.push(Box::new(Rectangle::new().width(Parent).height(rh - 32.0 - HEAD_H - 8.0).align_child(Center, Center)
            .child(Column::new(children![
                Rectangle::new().width(inner_w).height(34.0).align_child(Center, Center).child(icon("history", 26.0, th.text_dim.a(0.6))),
                Rectangle::new().width(inner_w).height(22.0).align_child(Center, Center)
                    .child(label(t("тут появятся прошлые вычисления"), 13.0, th.text_dim.c())),
            ]).gap(6.0))));
    } else {
        let row_h = 58.0;
        let fit = ((rh - 32.0 - HEAD_H - 8.0) / (row_h + 6.0)).floor() as usize;
        for (n, (expr, ans)) in ui.calc_hist.iter().take(fit).enumerate() {
            let id = crate::ui::id(format!("calc-h-{n}"));
            let (a1, a2) = (ans.clone(), ans.clone());
            let lit = hov.is(id);
            hl.push(Box::new(crate::motion::pressable(Rectangle::new().width(Parent).height(row_h).radius(crate::parts::own(14.0))
                .fill(if lit { th.tonal_hi() } else { Color::TRANSPARENT }).cursor(Pointer)
                .padding(Padding { top: 0.0, right: 12.0, bottom: 0.0, left: 12.0 })
                .on_hover(move |inside| Hover::set(id, inside))
                .on_click(move |b| {
                    if b == amane::Button::Right {
                        amane::spawn(&format!("printf '%s' '{}' | wl-copy", a1.replace('\'', "")));
                        crate::toast::show("info", t("ответ скопирован"), std::time::Duration::from_millis(1200));
                    } else {
                        // подставить ответ в строку / put the answer into the line
                        let cur = TextInput::text(INPUT);
                        let fresh = std::mem::take(&mut Ui::write().calc_fresh);
                        let next = if fresh || cur.trim().is_empty() { a2.clone() } else { format!("{cur}{a2}") };
                        TextInput::set_text(INPUT, &next);
                        Ui::write().calc_tick += 1;
                    }
                })
                .align_child(amane::End, Center)
                .child(Column::new(children![
                    Rectangle::new().width(inner_w - 24.0).height(18.0).align_child(amane::End, Center)
                        .child(label(tail(expr, 40), 12.5, th.text_dim.c())),
                    Rectangle::new().width(inner_w - 24.0).height(26.0).align_child(amane::End, Center)
                        .child(crate::ui::heading(format!("= {ans}"), 19.0, th.text.c())),
                ]).gap(2.0)), id)));
            hl.push(Box::new(gap(1.0, 6.0)));
        }
    }
    let right = Rectangle::new().width(rw).height(rh).radius(sz.tile_r() + 4.0).fill(th.surface.a(0.6)).padding(16.0).clip()
        .child(Column::new(hl).width(Parent));

    let card = Rectangle::new().width(W).height(H).radius(sz.zone_r()).fill(th.frame.c()).border(1.0, th.line.c())
        .shadow(Shadow::drop("#000000").opacity(0.35).blur(24.0).offset(0.0, 8.0))
        .padding(PAD)
        .child(Row::new(vec![Box::new(left), Box::new(gap(18.0, 1.0)), Box::new(right)]));
    let open = ui.calc;
    drop(ui);
    drop(hov);
    let card = crate::motion::pop(card, k);
    LayerWindow::new()
        .width(W + 60.0)
        .height(H + 60.0)
        .layer(Layer::Overlay)
        .keyboard(if open { Keyboard::Exclusive } else { Keyboard::None })
        .namespace("prismshell-calc")
        .on_key(on_key)
        .child(Rectangle::new().width(Parent).height(Parent).align_child(Center, Center).child(card))
}
