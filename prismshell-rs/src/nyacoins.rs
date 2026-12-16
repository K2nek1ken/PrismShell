// nyacoins в цвет палитры (docs/dev/DESIGN.md, раздел 5). Тема значков nyacoins стоит на Zafiro (решение неко; раньше — на Qogir,
// он остаётся запасным, если Zafiro не установлен): значки программ — от базовой темы, папки — её папки, перекрашенные
// акцентом шелла, а свои значки файлов (кассета, кинокамера, дискета на листе, картриджи) нарисованы цветами-заглушками трёх
// акцентов (nyacoins/tools/build.py, TONES). Шелл перекрашивает и то, и другое при старте и при каждой смене палитры (обои,
// «Цвета»), так что файловый менеджер идёт за обоями, как панель. Работает, только если nyacoins установлена
// (~/.local/share/icons/nyacoins); отключается в «Вид → цвета и обои».
// Папки Zafiro: вкладка и символ (#6f8a91) → тело файлов первого акцента, серое тело (#d8d8d8) → светлый тон акцента.
// Папки Qogir: синий (#6ba4e7, контур #003579; у мелких — #5294e2) → акцент, контур — тот же оттенок, только тёмный.
// nyacoins in the palette's colours (docs/dev/DESIGN.md, section 5). The nyacoins icon theme sits on Zafiro (neko's decision; it used
// to sit on Qogir, which stays as the fallback when Zafiro isn't installed): app icons come from the base theme, folders are its
// folders repainted with the shell's accent, and our own file icons (a cassette, a film camera, a floppy on a sheet, the
// cartridges) are drawn in stand-in colours for three accents (nyacoins/tools/build.py, TONES). The shell repaints both at start
// and on every palette change (the wallpaper, "Colours"), so the file manager follows the wallpaper like the bar does. It only
// works when nyacoins is installed (~/.local/share/icons/nyacoins); it can be turned off in "Look → colours and wallpaper".
// Zafiro's folders: the tab and the symbol (#6f8a91) → the first accent's file body, the grey body (#d8d8d8) → a light accent tone.
// Qogir's folders: the blue (#6ba4e7, outline #003579; #5294e2 on small ones) → the accent, the outline the same hue, only dark.

use std::fs;
use std::path::PathBuf;

use crate::theme::{from_hsl, to_hsl, Rgba};

// папки Qogir лежат по размерам / Qogir's folders lie by size
const SIZES: [&str; 8] = ["16", "22", "24", "32", "48", "96", "128", "scalable"];

// заглушки build.py: (тело, светлый символ) для акцентов 1, 2, 3 — менять только вместе с nyacoins/tools/build.py (TONES)
// build.py's stand-ins: (the body, the light symbol) for accents 1, 2, 3; change them only together with nyacoins/tools/build.py
// (TONES)
const STAND_INS: [(&str, &str); 3] = [("5b6a8c", "e6e9f2"), ("5e7a67", "e5efe8"), ("6e5a72", "efe6f0")];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Base {
    Zafiro,
    Qogir,
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

pub fn theme_dir() -> PathBuf {
    home().join(".local/share/icons/nyacoins")
}

// чистые значки файлов, с заглушками: отсюда шелл берёт их при каждой перекраске (install.sh кладёт копию сюда)
// the clean file icons, with the stand-ins: the shell takes them from here on every repaint (install.sh puts a copy here)
fn clean_files() -> PathBuf {
    theme_dir().join(".prismshell/mimetypes")
}

pub fn installed() -> bool {
    theme_dir().join("index.theme").exists()
}

// базовая тема: Zafiro (как бы ни назвал папку пакет), иначе Qogir / the base theme: Zafiro (whatever the package calls the
// folder), else Qogir
fn base() -> Option<(Base, PathBuf)> {
    let roots = [home().join(".local/share/icons"), home().join(".icons"), PathBuf::from("/usr/share/icons")];
    let zafiro = ["Zafiro-icons-Dark", "Zafiro-icons-Light", "Zafiro-icons", "zafiro-icon-theme"];
    for name in zafiro {
        for root in &roots {
            let d = root.join(name);
            if d.join("index.theme").exists() && d.join("places/48").is_dir() {
                return Some((Base::Zafiro, d));
            }
        }
    }
    roots.iter().map(|r| r.join("Qogir")).find(|d| d.join("index.theme").exists()).map(|d| (Base::Qogir, d))
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

// тон оттенка base: светлота l, насыщенность — её × k (как theme::tone_of) / a tone of base's hue: lightness l, saturation its
// own times k (like theme::tone_of)
fn tone(base: Rgba, l: f32, k: f32) -> String {
    let (h, s, _) = to_hsl(base);
    hex(from_hsl(h, (s * k).min(0.95), l))
}

// тот же оттенок, но тёмный (как контур папок Qogir: светлота 24%) / the same hue, only dark (like Qogir's folder outline: 24% lightness)
fn dark(accent: Rgba) -> String {
    let (h, s, _) = to_hsl(accent);
    hex(from_hsl(h, (s * 1.15).min(1.0), 0.24))
}

// цвета, в которые красим: три акцента палитры (третий — как его выводит тема) / the colours we paint with: the palette's three
// accents (the third the way the theme derives it)
struct Paint {
    accents: [Rgba; 3],
}

impl Paint {
    fn from(pal: &serde_json::Value) -> Option<Paint> {
        let get = |k: &str| pal.get(k).and_then(|v| v.as_str()).and_then(|s| Rgba::parse(s, true));
        let a1 = get("accent")?;
        let a2 = get("accent2").unwrap_or(a1);
        let frame = get("frame").unwrap_or(Rgba(25, 23, 21, 255));
        let surface = get("surface").unwrap_or(Rgba(39, 35, 30, 255));
        let a3 = crate::theme::Roles::derive(frame, surface, a1, a2).accent3;
        Some(Paint { accents: [a1, a2, a3] })
    }
    // тело значка файла и светлый символ на нём / a file icon's body and the light symbol on it
    fn body(&self, k: usize) -> String {
        tone(self.accents[k], 0.44, 0.75)
    }
    fn light(&self, k: usize) -> String {
        tone(self.accents[k], 0.93, 0.5)
    }
}

// заменить цвета #rrggbb (без учёта регистра); остальной текст не трогаем — в SVG регистр важен (viewBox, linearGradient).
// Первые mark цветов карты — признак «наш файл»: если ни одного нет, None
// swap #rrggbb colours (case-insensitively); the rest of the text stays as is: case matters in SVG (viewBox, linearGradient).
// The map's first mark colours say "our file": with none of them, None
fn swap_colors(svg: &str, map: &[(&str, &str)], mark: usize) -> Option<String> {
    let mut out = String::with_capacity(svg.len());
    let mut rest = svg;
    let mut ours = false;
    while let Some(i) = rest.find('#') {
        out.push_str(&rest[..=i]);
        rest = &rest[i + 1..];
        let code = rest.get(..6).map(str::to_ascii_lowercase);
        if let Some(n) = code.as_deref().and_then(|c| map.iter().position(|(from, _)| *from == c)) {
            ours |= n < mark;
            out.push_str(map[n].1.trim_start_matches('#'));
            rest = &rest[6..];
        }
    }
    out.push_str(rest);
    ours.then_some(out)
}

// записать, если поменялось; true — записали / write if it changed; true when written
fn put(path: &PathBuf, text: &str) -> bool {
    fs::read_to_string(path).ok().as_deref() != Some(text) && fs::write(path, text).is_ok()
}

// перекрасить папки базовой темы / repaint the base theme's folders
fn folders(paint: &Paint) -> usize {
    let Some((kind, src)) = base() else { return 0 };
    let accent = paint.accents[0];
    let mut n = 0;
    match kind {
        Base::Zafiro => {
            // у Zafiro папки одним масштабируемым набором; мелкие перекрашенные папки Qogir, если остались, убираем — иначе
            // они перебили бы новые на малых размерах
            // Zafiro has its folders as one scalable set; small repainted Qogir folders, if any are left, go away, or they'd
            // beat the new ones at small sizes
            for size in &SIZES[..7] {
                let _ = fs::remove_dir_all(theme_dir().join(size).join("places"));
            }
            let out = theme_dir().join("scalable/places");
            let _ = fs::create_dir_all(&out);
            let (tab, body) = (paint.body(0), tone(accent, 0.85, 0.45));
            let map = [("6f8a91", tab.as_str()), ("d8d8d8", body.as_str())];
            let Ok(list) = fs::read_dir(src.join("places/48")) else { return 0 };
            for e in list.flatten() {
                let name = e.file_name();
                if !name.to_string_lossy().ends_with(".svg") {
                    continue;
                }
                // ссылки читаются насквозь и пишутся обычными файлами / links are read through and written as plain files
                let Ok(svg) = fs::read_to_string(e.path()) else { continue };
                if let Some(new) = swap_colors(&svg, &map, 1) {
                    n += usize::from(put(&out.join(&name), &new));
                }
            }
        }
        Base::Qogir => {
            let a = hex(accent);
            let outline = dark(accent);
            let map = [("6ba4e7", a.as_str()), ("5294e2", a.as_str()), ("003579", outline.as_str()), ("003479", outline.as_str())];
            for size in SIZES {
                let Ok(list) = fs::read_dir(src.join(size).join("places")) else { continue };
                let out = theme_dir().join(size).join("places");
                let _ = fs::create_dir_all(&out);
                for e in list.flatten() {
                    let name = e.file_name();
                    if !name.to_string_lossy().ends_with(".svg") {
                        continue;
                    }
                    let Ok(svg) = fs::read_to_string(e.path()) else { continue };
                    if let Some(new) = swap_colors(&svg, &map, 2) {
                        n += usize::from(put(&out.join(&name), &new));
                    }
                }
            }
        }
    }
    n
}

// перекрасить свои значки файлов из чистых копий / repaint our own file icons from the clean copies
fn files(paint: &Paint) -> usize {
    let Ok(list) = fs::read_dir(clean_files()) else { return 0 };
    let tones: Vec<(String, String)> = (0..3).map(|k| (paint.body(k), paint.light(k))).collect();
    let map: Vec<(&str, &str)> = STAND_INS.iter().zip(&tones)
        .flat_map(|((b, l), (tb, tl))| [(*b, tb.as_str()), (*l, tl.as_str())]).collect();
    let out = theme_dir().join("scalable/mimetypes");
    let _ = fs::create_dir_all(&out);
    let mut n = 0;
    for e in list.flatten() {
        let Ok(svg) = fs::read_to_string(e.path()) else { continue };
        if let Some(new) = swap_colors(&svg, &map, map.len()) {
            n += usize::from(put(&out.join(e.file_name()), &new));
        }
    }
    n
}

// GTK замечает новые значки по времени изменения папки темы / GTK notices new icons by the theme folder's change time
fn poke() {
    let _ = fs::File::open(theme_dir()).and_then(|f| f.set_modified(std::time::SystemTime::now()));
}

// перекрасить папки и файлы в палитру (в фоне) / repaint the folders and files with the palette (in the background)
pub fn recolor(pal: serde_json::Value) {
    if !installed() || !crate::theme::setting_bool("nyacoinsFolders", true) {
        return;
    }
    let Some(paint) = Paint::from(&pal) else { return };
    crate::sys::bg(move || {
        let (a, b) = (folders(&paint), files(&paint));
        if a + b > 0 {
            poke();
            eprintln!("prismshell: nyacoins: {a} folder and {b} file icons repainted {}", hex(paint.accents[0]));
        }
    });
}

// выключили — убрать перекрашенные папки (снова видны папки базовой темы) и вернуть файлам цвета-заглушки
// turned off: remove the repainted folders (the base theme's own show again) and give the files back their stand-in colours
pub fn reset() {
    crate::sys::bg(|| {
        for size in SIZES {
            let _ = fs::remove_dir_all(theme_dir().join(size).join("places"));
        }
        if let Ok(list) = fs::read_dir(clean_files()) {
            let out = theme_dir().join("scalable/mimetypes");
            for e in list.flatten() {
                let _ = fs::copy(e.path(), out.join(e.file_name()));
            }
        }
        poke();
    });
}

// при старте: из уже посчитанной палитры / at start: from the palette already computed
pub fn start() {
    let pal = fs::read_to_string(crate::theme::config_dir().join("palette.json")).ok()
        .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    if let Some(pal) = pal {
        recolor(pal);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_our_files_are_swapped_and_case_is_kept() {
        let map = [("6f8a91", "#112233"), ("d8d8d8", "#445566")];
        // серое тело без вкладки — не папка / a grey body without the tab isn't a folder
        assert_eq!(swap_colors(r##"<rect fill="#D8D8D8"/>"##, &map, 1), None);
        let got = swap_colors(r##"<svg viewBox="0 0 48 48"><path style="fill:#6F8A91"/><rect fill="#d8d8d8"/></svg>"##, &map, 1).unwrap();
        assert_eq!(got, r##"<svg viewBox="0 0 48 48"><path style="fill:#112233"/><rect fill="#445566"/></svg>"##);
    }

    #[test]
    fn the_third_accent_and_tones_come_out() {
        let pal = serde_json::json!({"accent": "#e5d0b3", "accent2": "#d0d7ad", "frame": "#191715", "surface": "#27231e"});
        let p = Paint::from(&pal).unwrap();
        // третий акцент отличается от первых двух / the third accent differs from the first two
        assert!(p.accents[2] != p.accents[0] && p.accents[2] != p.accents[1]);
        // тело тёмнее символа / the body is darker than the symbol
        let l = |s: String| to_hsl(Rgba::parse(&s, false).unwrap()).2;
        for k in 0..3 {
            assert!(l(p.body(k)) < 0.5 && l(p.light(k)) > 0.9);
        }
    }
}
