// буфер обмена (Super+V) на cliphist — тот же журнал, что у старого шелла. С 15.12 — полноценный менеджер по канону (неко: «буфер
// и калькулятор сильнее всего выделяются»): крупный заголовок, поиск, слева записи плитками (вид записи кругом: текст, ссылка,
// путь, код, цвет, картинка — с миниатюрой), справа запись целиком и действия. ↑↓ — выбор, Enter — скопировать, Delete —
// удалить, ПКМ — меню записи, Esc — закрыть. Список читается в отдельном потоке при открытии, картинки раскладываются в кэш
// the clipboard (Super+V) on cliphist, the same history as the old shell. Since 15 Dec a full manager after the canon (neko:
// "the clipboard and the calculator stand out the most"): a big heading, search, the entries as tiles on the left (the kind in a
// circle: text, link, path, code, colour, picture with a thumbnail), the whole entry and its actions on the right. ↑↓ select,
// Enter copies, Delete removes, right-click opens the entry menu, Esc closes. The list is read on a separate thread on opening,
// pictures are decoded into a cache

use std::thread;

use amane::{
    Button, Center, Color, Column, Full, Image, Key, Keyboard, Layer, LayerWindow, Padding, Parent, Pointer, Rectangle, Row,
    Service, Shadow, Stack, TextInput, Widget, children,
};

use crate::l10n::t;
use crate::state::{Hover, Ui};
use crate::theme::Theme;
use crate::ui::{gap, icon, label};

const INPUT: &str = "clipboard";

#[derive(Clone, Debug)]
pub struct ClipItem {
    pub line: String, // строка cliphist целиком (с номером) — по ней он и декодирует / the whole cliphist line (with its number): it decodes by it
    pub text: String,
    pub image: bool,
}

// одинарные кавычки для sh: 'it'\''s' / single quotes for sh: 'it'\''s'
pub fn sh_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

fn load() {
    thread::spawn(|| {
        let out = amane::output("cliphist list 2>/dev/null | head -n 300");
        let items: Vec<ClipItem> = out
            .lines()
            .filter(|l| !l.is_empty())
            .map(|l| {
                let text = l.split_once('\t').map(|(_, t)| t).unwrap_or(l).to_string();
                ClipItem { line: l.to_string(), image: text.starts_with("[[ binary data"), text }
            })
            .collect();
        // закреплённое — сверху, своим списком (живёт и после очистки истории), как в клавиатуре Google (неко, 15.12)
        // the pinned ones on top, from their own list (they live on after the history is wiped), as in Google's keyboard
        let pins = pins();
        let mut merged: Vec<ClipItem> = pins.iter().map(|p| items.iter().find(|i| i.text == *p).cloned()
            .unwrap_or_else(|| ClipItem { line: String::new(), text: p.clone(), image: false })).collect();
        merged.extend(items.into_iter().filter(|i| !pins.contains(&i.text)));
        PINNED_N.store(pins.len(), std::sync::atomic::Ordering::Relaxed);
        Ui::write().clip_items = merged;
    });
}

static PINNED_N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn pins_file() -> std::path::PathBuf {
    crate::theme::config_dir().join("clip-pins.json")
}

pub fn pins() -> Vec<String> {
    std::fs::read_to_string(pins_file()).ok().and_then(|t| serde_json::from_str::<Vec<String>>(&t).ok()).unwrap_or_default()
}

pub fn is_pinned(text: &str) -> bool {
    pins().iter().any(|p| p == text)
}

pub fn toggle_pin(text: &str) {
    let mut list = pins();
    if let Some(i) = list.iter().position(|p| p == text) {
        list.remove(i);
    } else {
        list.insert(0, text.to_string());
    }
    let _ = std::fs::write(pins_file(), serde_json::to_string(&list).unwrap_or_default());
    load();
}

pub fn toggle() {
    let mut ui = Ui::write();
    let open = !ui.clip;
    ui.close_all();
    if open {
        ui.clip = true;
        crate::motion::go(&mut ui.clip_k, 1.0);
        ui.clip_sel = 0;
        ui.clip_top = 0;
        ui.clip_query.clear();
        drop(ui);
        load();
    }
}

fn shown(items: &[ClipItem], query: &str) -> Vec<usize> {
    let q = query.to_lowercase();
    // и в другой раскладке — забыл переключить / and in the other layout, for a forgotten switch
    let alt = crate::l10n::other_layout(&q);
    items.iter().enumerate().filter(|(_, i)| {
        let t = i.text.to_lowercase();
        q.is_empty() || t.contains(&q) || alt.as_deref().is_some_and(|a| t.contains(a))
    }).map(|(n, _)| n).collect()
}

fn pick(n: usize) {
    let it = Ui::read().clip_items.get(n).cloned();
    if let Some(it) = it {
        copy_item(&it);
    }
    let mut ui = Ui::write();
    ui.clip = false;
    crate::motion::go(&mut ui.clip_k, 0.0);
}

// закреплённое, которого уже нет в истории, копируется прямо текстом / a pinned one no longer in the history is copied as text
fn copy_item(it: &ClipItem) {
    if it.line.is_empty() {
        amane::spawn(&format!("printf '%s' {} | wl-copy", sh_quote(&it.text)));
    } else {
        amane::spawn(&format!("printf '%s' {} | cliphist decode | wl-copy", sh_quote(&it.line)));
    }
}

pub fn pick_item(it: &ClipItem) {
    copy_item(it);
    let mut ui = Ui::write();
    ui.clip = false;
    crate::motion::go(&mut ui.clip_k, 0.0);
}

// для меню записи: скопировать / удалить / сохранить картинку / for the entry menu: copy / delete / save the image

pub fn remove_line(line: &str) {
    amane::spawn(&format!("printf '%s' {} | cliphist delete", sh_quote(line)));
    Ui::write().clip_items.retain(|i| i.line != line);
}

// картинку — в ~/Pictures/prismshell (или «Изображения»), и, если просили, — в обои (wallpaper.txt общий со старым шеллом)
// the picture goes to ~/Pictures/prismshell (or the localised Pictures folder) and, if asked, becomes the wallpaper (wallpaper.txt is shared with the old shell)
pub fn save_image(line: &str, wallpaper: bool) {
    let line = line.to_string();
    crate::sys::bg(move || {
        let pics = crate::sys::run(&["xdg-user-dir", "PICTURES"]).out.trim().to_string();
        let home = std::env::var("HOME").unwrap_or_default();
        let base = if pics.is_empty() || pics == home { format!("{home}/Pictures") } else { pics };
        let dir = format!("{base}/prismshell");
        let _ = std::fs::create_dir_all(&dir);
        let file = format!("{dir}/clip-{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S"));
        let ok = crate::sys::sh("printf '%s' \"$1\" | cliphist decode > \"$2\"", &[&line, &file]).ok;
        if !ok {
            return;
        }
        if wallpaper {
            let _ = std::fs::write(crate::theme::config_dir().join("wallpaper.txt"), &file);
        } else {
            crate::sys::run(&["notify-send", "-a", "PrismShell", "-i", &file, crate::l10n::t("Картинка сохранена"), &file]);
        }
    });
}

// ─── вид: сетка карточек, как буфер в клавиатуре Google (неко, 15.12) / the view: a grid of cards, like the clipboard in
// Google's keyboard (neko, 15 Dec) ───

const W: f32 = 880.0;
const H: f32 = 600.0;
const PAD: f32 = 22.0;
const COLS: usize = 3;
const CARD_H: f32 = 112.0;
const GAP: f32 = 12.0;
const CAP_H: f32 = 30.0;
const HEAD_H: f32 = 44.0;
const FIELD_H: f32 = 44.0;
const HINT_H: f32 = 20.0;

fn grid_h() -> f32 {
    H - 2.0 * PAD - HEAD_H - 14.0 - FIELD_H - 10.0 - HINT_H - 8.0
}

thread_local! {
    static POINTER: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((0.0, 0.0)) };
}

fn anchor() -> crate::menu::Anchor {
    let (px, py) = POINTER.with(|c| c.get());
    let (sw, sh) = crate::ui::screen();
    let (x0, y0) = ((sw - W) / 2.0, (sh - H) / 2.0);
    crate::menu::Anchor::BottomLeft { left: x0 + px, bottom: sh - (y0 + py), screen_w: sw }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Link,
    Path,
    Code,
    Colour,
    Picture,
}

fn kind_of(it: &ClipItem) -> Kind {
    if it.image {
        return Kind::Picture;
    }
    let s = it.text.trim();
    let hex = s.strip_prefix('#').is_some_and(|h| matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit()));
    if hex {
        Kind::Colour
    } else if s.starts_with("http://") || s.starts_with("https://") || s.starts_with("www.") {
        Kind::Link
    } else if (s.starts_with('/') || s.starts_with("~/")) && !s.contains('\n') {
        Kind::Path
    } else if s.contains('\n') && (s.contains('{') || s.contains(';') || s.contains("fn ") || s.contains("=>")) {
        Kind::Code
    } else {
        Kind::Text
    }
}

const VIDEO: [&str; 7] = ["mp4", "mkv", "webm", "mov", "avi", "m4v", "gif"];
const PICTURE: [&str; 6] = ["png", "jpg", "jpeg", "webp", "bmp", "svg"];

fn ext_of(p: &str) -> String {
    std::path::Path::new(p).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn is_video(p: &str) -> bool {
    VIDEO.contains(&ext_of(p).as_str())
}

// одна строка — путь или file:// к существующей картинке или видео / one line, a path or file:// to an existing picture or video
fn media_of(text: &str) -> Option<String> {
    let s = text.trim();
    if s.contains('\n') {
        return None;
    }
    let p = s.strip_prefix("file://").unwrap_or(s);
    let p = if let Some(rest) = p.strip_prefix("~/") { format!("{}/{rest}", std::env::var("HOME").unwrap_or_default()) } else { p.to_string() };
    // %20 и прочее в file:// / %20 and the like in file://
    let p = if s.starts_with("file://") { decode(&p) } else { p };
    let e = ext_of(&p);
    (p.starts_with('/') && (VIDEO.contains(&e.as_str()) || PICTURE.contains(&e.as_str())) && std::path::Path::new(&p).exists()).then_some(p)
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len()
            && let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
            out.push(v);
            i += 3;
            continue;
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// картинка — сама; у видео — кадр-постер, его делает ffmpeg в фоне (как у живых обоев) / a picture is itself; a video gets a
// poster frame that ffmpeg makes in the background (as for live wallpapers)
fn media_thumb(p: &str) -> Option<String> {
    if !is_video(p) {
        return Some(p.to_string());
    }
    let ready = crate::wallpaper::still(p);
    if !ready.is_empty() {
        return Some(ready);
    }
    use md5::{Digest, Md5};
    let hexs: String = Md5::digest(p.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let poster = format!("{}/.cache/prismshell/wall-posters/{hexs}.jpg", std::env::var("HOME").unwrap_or_default());
    if std::path::Path::new(&poster).exists() {
        return Some(poster);
    }
    let mut m = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if m.get_or_insert_with(Default::default).insert(poster.clone()) {
        let p = p.to_string();
        crate::sys::bg(move || {
            crate::palette::still(&p);
            crate::theme::touch();
        });
    }
    None
}

fn colour_of(s: &str) -> Option<Color> {
    let h = s.trim().trim_start_matches('#');
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    match h.len() {
        3 => {
            let d: Vec<u8> = h.chars().filter_map(|c| c.to_digit(16)).map(|v| (v * 17) as u8).collect();
            (d.len() == 3).then(|| Color::rgba(d[0], d[1], d[2], 255))
        }
        6 => Some(Color::rgba(p(0)?, p(2)?, p(4)?, 255)),
        8 => Some(Color::rgba(p(0)?, p(2)?, p(4)?, p(6)?)),
        _ => None,
    }
}

// картинка записи — в кэш, один раз; пока раскладывается — None / an entry's picture into the cache, once; None while it's
// being decoded
static MAKING: std::sync::Mutex<Option<std::collections::HashSet<String>>> = std::sync::Mutex::new(None);

fn picture(line: &str) -> Option<String> {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in line.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell/clip");
    let path = dir.join(format!("{h:016x}.png"));
    let p = path.to_string_lossy().into_owned();
    if path.exists() {
        return Some(p);
    }
    let mut m = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let set = m.get_or_insert_with(Default::default);
    if set.insert(p.clone()) {
        let line = line.to_string();
        crate::sys::bg(move || {
            let _ = std::fs::create_dir_all(&dir);
            let tmp = path.with_extension("part");
            let ok = crate::sys::sh("printf '%s' \"$1\" | cliphist decode > \"$2\"", &[&line, &tmp.to_string_lossy()]).ok;
            if ok && std::fs::rename(&tmp, &path).is_ok() {
                crate::theme::touch();
            }
        });
    }
    None
}

// строки сетки: подпись раздела или ряд карточек (номера в отфильтрованном списке) / the grid's lines: a section caption or a
// row of cards (positions in the filtered list)
enum Line {
    Cap(&'static str),
    Cards(Vec<usize>),
}

fn lines(found: &[usize]) -> Vec<Line> {
    let pinned = PINNED_N.load(std::sync::atomic::Ordering::Relaxed);
    let (a, b): (Vec<usize>, Vec<usize>) = (0..found.len()).partition(|&pos| found[pos] < pinned);
    let mut out = Vec::new();
    for (cap, part) in [(t("Закреплённое"), a), (t("Недавнее"), b)] {
        if part.is_empty() {
            continue;
        }
        out.push(Line::Cap(cap));
        for chunk in part.chunks(COLS) {
            out.push(Line::Cards(chunk.to_vec()));
        }
    }
    out
}

fn line_h(l: &Line) -> f32 {
    match l {
        Line::Cap(_) => CAP_H,
        Line::Cards(_) => CARD_H + GAP,
    }
}

// первая показанная строка так, чтобы выбранная карточка была видна / the first shown line so the selected card is visible
fn top_for(ls: &[Line], sel: usize, top: usize) -> usize {
    let at = ls.iter().position(|l| matches!(l, Line::Cards(v) if v.contains(&sel))).unwrap_or(0);
    let mut t = top.min(ls.len().saturating_sub(1));
    // подпись раздела над первой строкой — вместе с ней / the section caption above a first row goes with it
    let want = if at > 0 && matches!(ls[at - 1], Line::Cap(_)) { at - 1 } else { at };
    if want < t {
        t = want;
    }
    loop {
        let h: f32 = ls[t..=at].iter().map(line_h).sum();
        if h <= grid_h() + GAP || t >= at {
            break;
        }
        t += 1;
    }
    t
}

fn remove_selected() {
    let it = { let ui = Ui::read(); shown(&ui.clip_items, &ui.clip_query).get(ui.clip_sel).and_then(|&n| ui.clip_items.get(n)).cloned() };
    if let Some(it) = it {
        if it.line.is_empty() {
            toggle_pin(&it.text);
        } else {
            remove_line(&it.line);
        }
        let count = { let ui = Ui::read(); shown(&ui.clip_items, &ui.clip_query).len() };
        let mut ui = Ui::write();
        ui.clip_sel = ui.clip_sel.min(count.saturating_sub(1));
    }
}

// очистка не трогает закреплённое / wiping leaves the pinned ones alone
fn clear_all() {
    amane::spawn("cliphist wipe");
    load();
}

fn pin_selected() {
    let it = { let ui = Ui::read(); shown(&ui.clip_items, &ui.clip_query).get(ui.clip_sel).and_then(|&n| ui.clip_items.get(n)).cloned() };
    if let Some(it) = it.filter(|i| !i.image) {
        toggle_pin(&it.text);
    }
}

fn selected_index() -> Option<usize> {
    let ui = Ui::read();
    shown(&ui.clip_items, &ui.clip_query).get(ui.clip_sel).copied()
}

fn on_key(key: Key) {
    if key == Key::Escape && crate::menu::esc_first() {
        return;
    }
    if key == Key::Delete {
        remove_selected();
        return;
    }
    // Ctrl+P — закрепить / открепить / Ctrl+P pins / unpins
    if amane::last_chord().is_some_and(|c| c.ctrl && crate::fm::letter(&c.key.to_lowercase()) == "p") {
        pin_selected();
        return;
    }
    let count = {
        let ui = Ui::read();
        shown(&ui.clip_items, &ui.clip_query).len()
    };
    let mut ui = Ui::write();
    match key {
        Key::Right if ui.clip_sel + 1 < count => ui.clip_sel += 1,
        Key::Left => ui.clip_sel = ui.clip_sel.saturating_sub(1),
        Key::Down | Key::Up => {
            // по рядам сетки, как глазом видно (разделы рвут счёт по три) / by the grid's rows as seen (the sections break
            // the count of three)
            let rows: Vec<Vec<usize>> = lines(&shown(&ui.clip_items, &ui.clip_query)).into_iter()
                .filter_map(|l| if let Line::Cards(v) = l { Some(v) } else { None }).collect();
            if let Some(r) = rows.iter().position(|v| v.contains(&ui.clip_sel)) {
                let col = rows[r].iter().position(|&p| p == ui.clip_sel).unwrap_or(0);
                let to = if key == Key::Down { rows.get(r + 1) } else { r.checked_sub(1).and_then(|i| rows.get(i)) };
                if let Some(v) = to {
                    ui.clip_sel = v[col.min(v.len() - 1)];
                }
            }
        }
        Key::Escape => {
            ui.clip = false;
            crate::motion::go(&mut ui.clip_k, 0.0);
        }
        _ => {}
    }
}

fn card(th: &Theme, hov: &Hover, it: &ClipItem, n: usize, pos: usize, w: f32, on: bool, r: f32) -> Rectangle {
    let id = crate::ui::id(format!("clip-card-{pos}"));
    let kd = kind_of(it);
    let lit = crate::motion::morph_soft(crate::ui::id(format!("{id}-lit")), hov.is(id) || on).clamp(0.0, 1.0);
    let fill = crate::parts::mix_color(th.surface.c(), th.text.c(), 0.07 * lit);
    let inner_w = w - 32.0;
    // путь к картинке или видео (и file://…) — превью вместо пути (неко, 16.12) / a path to a picture or video (and file://…):
    // a preview instead of the path (neko, 16 Dec)
    if let Some(p) = media_of(&it.text).filter(|_| !it.image) {
        let name = std::path::Path::new(&p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let face: Box<dyn Widget> = match media_thumb(&p) {
            Some(t) if Image::loaded(&t) => Box::new(Rectangle::new().width(w).height(CARD_H).fill(crate::ui::small_cover(t, w, CARD_H))),
            _ => Box::new(Rectangle::new().width(w).height(CARD_H).align_child(Center, Center)
                .child(icon(if is_video(&p) { "movie" } else { "image" }, 24.0, th.text_dim.c()))),
        };
        let caption = Rectangle::new().width(w).height(CARD_H).padding(10.0).align_child(amane::Start, amane::End)
            .child(Rectangle::new().width(inner_w).height(22.0).radius(Full).fill(th.frame.a(0.75)).padding(Padding { top: 0.0, right: 10.0, bottom: 0.0, left: 10.0 })
                .align_child(amane::Start, Center).child(label(name, 11.0, th.text.c()).elide()));
        return media_card(th, hov, id, it, n, pos, w, on, r, fill, Stack::new(vec![face, Box::new(caption)]));
    }
    let body: Box<dyn Widget> = match kd {
        Kind::Picture => match picture(&it.line) {
            Some(p) if Image::loaded(&p) => Box::new(Rectangle::new().width(w).height(CARD_H).fill(crate::ui::small_cover(p, w, CARD_H))),
            _ => Box::new(Rectangle::new().width(w).height(CARD_H).align_child(Center, Center).child(icon("image", 24.0, th.text_dim.c()))),
        },
        Kind::Colour => {
            let c = colour_of(&it.text).unwrap_or(th.accent.c());
            Box::new(Rectangle::new().width(w).height(CARD_H).padding(16.0).child(Row::new(children![
                Rectangle::new().width(CARD_H - 32.0).height(CARD_H - 32.0).radius(Full).fill(c).border(1.0, th.line.c()),
                gap(16.0, 1.0),
                crate::ui::heading(it.text.trim(), 18.0, th.text.c()),
            ]).align(Center)))
        }
        _ => Box::new(Rectangle::new().width(w).height(CARD_H).padding(16.0).child(
            if kd == Kind::Code {
                crate::ui::para(it.text.trim().to_string(), 12.0, th.text.c(), inner_w, 5)
            } else {
                crate::ui::para_b(it.text.trim().to_string(), 14.0, th.text.c(), inner_w, 4)
            })),
    };
    let mut layers: Vec<Box<dyn Widget>> = vec![body];
    // закреплённое — булавка в углу / a pinned one: a pin in the corner
    if it.line.is_empty() || PINNED_N.load(std::sync::atomic::Ordering::Relaxed) > n {
        layers.push(Box::new(Rectangle::new().width(w).height(CARD_H).padding(10.0).align_child(amane::End, amane::Start)
            .child(icon("pushpin", 12.0, th.accent.c()))));
    }
    let base = Rectangle::new().width(w).height(CARD_H).radius(r).fill(fill).clip().cursor(Pointer);
    let base = if on { base.border(2.0, th.accent.c()) } else { base };
    crate::motion::pressable(base
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |b| match b {
            Button::Right => {
                Ui::write().clip_sel = pos;
                let e = Ui::read().clip_items.get(n).cloned();
                if let Some(e) = e {
                    crate::objects::clip_entry(&e, anchor());
                }
            }
            _ => pick(n),
        })
        .child(Stack::new(layers)), id)
}

#[allow(clippy::too_many_arguments)]
fn media_card(th: &Theme, _hov: &Hover, id: &'static str, _it: &ClipItem, n: usize, pos: usize, w: f32, on: bool, r: f32, fill: Color,
              body: Stack) -> Rectangle {
    let base = Rectangle::new().width(w).height(CARD_H).radius(r).fill(fill).clip().cursor(Pointer);
    let base = if on { base.border(2.0, th.accent.c()) } else { base };
    crate::motion::pressable(base
        .on_hover(move |inside| Hover::set(id, inside))
        .on_click(move |b| match b {
            Button::Right => {
                Ui::write().clip_sel = pos;
                let e = Ui::read().clip_items.get(n).cloned();
                if let Some(e) = e {
                    crate::objects::clip_entry(&e, anchor());
                }
            }
            _ => pick(n),
        })
        .child(body), id)
}

fn close() {
    let mut ui = Ui::write();
    ui.clip = false;
    crate::motion::go(&mut ui.clip_k, 0.0);
}

pub fn view() -> LayerWindow {
    let th = Theme::read();
    let ui = Ui::read();
    let hov = Hover::read();
    let k = ui.clip_k.value();
    if !(ui.clip || k > 0.01) {
        return crate::popup::idle("prismshell-popup");
    }
    if TextInput::text(INPUT) != ui.clip_query {
        TextInput::set_text(INPUT, &ui.clip_query);
    }
    let sz = crate::parts::Sz::of(H);
    let inner = W - 2.0 * PAD;
    let found = shown(&ui.clip_items, &ui.clip_query);
    let total = ui.clip_items.len();
    let sel = ui.clip_sel.min(found.len().saturating_sub(1));

    // ── шапка: крупное название, сколько записей, кнопки справа / the header: a big title, the count, buttons on the right ──
    let sub = if total == 0 { String::new() } else if found.len() != total { format!("{} {} {total}", found.len(), t("из")) } else { format!("{total} {}", t("в истории")) };
    let mut right: Vec<Box<dyn Widget>> = Vec::new();
    if total > PINNED_N.load(std::sync::atomic::Ordering::Relaxed) {
        let (b, _) = crate::parts::tonal_btn(&th, &hov, sz, "clip-wipe", "bin", t("очистить"), clear_all);
        right.push(Box::new(b));
    }
    let header = Row::new(children![
        crate::ui::heading(t("Буфер обмена"), 26.0, th.text.c()),
        gap(14.0, 1.0),
        label(sub, 13.0, th.text_dim.c()),
        gap(Parent, 1.0),
        Row::new(right).align(Center),
    ]).align(Center).width(Parent).height(HEAD_H);

    let input = TextInput::new(INPUT).size(crate::ui::fs(15.0)).focused().color(th.text.c()).placeholder(t("найти в буфере…"))
        .on_change(|text| {
            let mut ui = Ui::write();
            ui.clip_query = text;
            ui.clip_sel = 0;
            ui.clip_top = 0;
        })
        .on_submit(|_| {
            if let Some(n) = selected_index() {
                pick(n);
            }
        });
    let field = Rectangle::new().width(Parent).height(FIELD_H).radius(Full).fill(th.surface.c())
        .padding(Padding { top: 0.0, right: 18.0, bottom: 0.0, left: 16.0 }).align_child(amane::Start, Center)
        .child(Row::new(children![icon("search", 16.0, th.text_dim.c()), gap(12.0, 1.0), input]).align(Center).width(Parent));

    // ── сетка / the grid ──
    let gh = grid_h();
    let cw = ((inner - GAP * (COLS as f32 - 1.0)) / COLS as f32).floor();
    let r = sz.tile_r() + 4.0;
    let grid: Box<dyn Widget> = if found.is_empty() {
        Box::new(Rectangle::new().width(inner).height(gh).align_child(Center, Center).child(Column::new(children![
            Rectangle::new().width(inner).height(34.0).align_child(Center, Center).child(icon("clipboard", 28.0, th.text_dim.a(0.6))),
            Rectangle::new().width(inner).height(22.0).align_child(Center, Center).child(label(
                if total == 0 { crate::l10n::v("буфер пуст — скопируй что-нибудь", "буфер пуст. скопируй что-нибудь.") } else { t("ничего не нашлось") }, 14.0, th.text_dim.c())),
        ]).gap(8.0)))
    } else {
        let ls = lines(&found);
        let top = top_for(&ls, sel, ui.clip_top);
        let mut col: Vec<Box<dyn Widget>> = Vec::new();
        let mut used = 0.0;
        for l in ls.iter().skip(top) {
            // последняя строка может выглядывать срезанной — видно, что ниже есть ещё / the last row may peek out cut off, so
            // it shows there's more below
            if used > gh {
                break;
            }
            used += line_h(l);
            match l {
                Line::Cap(c) => col.push(Box::new(Rectangle::new().width(inner).height(CAP_H).align_child(amane::Start, Center)
                    .padding(Padding { top: 0.0, right: 0.0, bottom: 0.0, left: 4.0 })
                    .child(label(c.to_string(), 13.0, th.text_dim.c()).weight(amane::Weight::Bold)))),
                Line::Cards(v) => {
                    let row: Vec<Box<dyn Widget>> = v.iter().map(|&pos| {
                        let n = found[pos];
                        Box::new(card(&th, &hov, &ui.clip_items[n], n, pos, cw, pos == sel, r)) as Box<dyn Widget>
                    }).collect();
                    col.push(Box::new(Rectangle::new().width(inner).height(CARD_H + GAP).child(Row::new(row).gap(GAP))));
                }
            }
        }
        let n_lines = ls.len();
        let count = found.len();
        Box::new(Rectangle::new().width(inner).height(gh).clip()
            .on_scroll(move |s| {
                let n = crate::ui::steps("clipboard", s.y);
                if n == 0 {
                    return;
                }
                let mut ui = Ui::write();
                let step = (n.unsigned_abs() as usize) * COLS;
                ui.clip_sel = if n > 0 { (ui.clip_sel + step).min(count.saturating_sub(1)) } else { ui.clip_sel.saturating_sub(step) };
                let _ = n_lines;
            })
            .child(Column::new(col)))
    };
    let top_now = if found.is_empty() { 0 } else { top_for(&lines(&found), sel, ui.clip_top) };

    let hint = if crate::theme::hints() { t("стрелки — выбор · Enter — скопировать · Ctrl+P — закрепить · Delete — удалить · Esc — закрыть") } else { "" };
    let card = Rectangle::new().width(W).height(H).radius(sz.zone_r()).fill(th.frame.c()).border(1.0, th.line.c())
        .shadow(Shadow::drop("#000000").opacity(0.35).blur(24.0).offset(0.0, 8.0))
        .padding(PAD)
        .on_move(|p| POINTER.with(|c| c.set((p.x, p.y))))
        .child(Column::new(children![
            header,
            gap(1.0, 14.0),
            field,
            gap(1.0, 10.0),
            grid,
            gap(1.0, 8.0),
            Rectangle::new().width(inner).height(HINT_H).align_child(Center, Center).child(label(hint, 11.5, th.text_dim.c())),
        ]));
    let open = ui.clip;
    let stale = ui.clip_top != top_now;
    drop(ui);
    drop(hov);
    if stale {
        Ui::write().clip_top = top_now;
    }
    // щелчок по самой карточке — не мимо / a click on the card itself isn't a miss
    let card = crate::motion::pop(card.on_click(|_| {}), k);
    // окно — во весь экран: щелчок мимо карточки закрывает буфер (неко, 16.12) / the window is full-screen: a click past the
    // card closes the clipboard (neko, 16 Dec)
    LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .keyboard(if open { Keyboard::Exclusive } else { Keyboard::None })
        .namespace("prismshell-popup")
        .on_key(on_key)
        .on_press(|_| crate::menu::dismiss(false))
        .child(Rectangle::new().width(Parent).height(Parent).align_child(Center, Center)
            .on_click(|_| if Ui::read().clip { close() })
            .child(card))
}
