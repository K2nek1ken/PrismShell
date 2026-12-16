// значки в цвет акцента (неко, 20.11: «красить фигуры иконок в акцент… тестить с включённым „красить иконки в акцент“, чтобы
// можно было нормально видеть, что на иконке»). Как «тематические значки» Android: значок переводится в яркость и
// раскрашивается по лесенке тонов акцента — тёмное становится тёмным тоном, светлое светлым. Чтобы рисунок читался и у
// плоских значков, яркость растягивается на весь диапазон (самое тёмное → низ лесенки, самое светлое → верх). Готовые
// картинки лежат в ~/.cache/prismshell/tint, имя — хэш пути, времени изменения, акцента и темы; считаются в фоне, а пока не
// готовы, показывается обычный значок. Выключатель iconTint
// icons in the accent colour (neko, 20 Nov: "colour the icon shapes in the accent… test with 'tint icons in the accent' on so
// you can still properly see what's on the icon"). Like Android's "themed icons": the icon is turned into brightness and painted
// along a ladder of accent tones, dark becomes a dark tone, light a light one. So the drawing reads on flat icons too, the
// brightness is stretched over the whole range (the darkest to the ladder's bottom, the lightest to its top). Finished pictures
// live in ~/.cache/prismshell/tint, named by a hash of the path, mtime, accent and theme; they're made in the background, and until
// they're ready the ordinary icon shows. The iconTint switch

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use amane::Service;

use crate::theme::{Rgba, Theme, from_hsl, to_hsl};

const SIDE: u32 = 128;

// готовые картинки будят окна, которые показывают значки / finished pictures wake the windows showing icons
pub struct Tinted {
    pub done: u64,
}

impl Service for Tinted {
    fn new() -> Self {
        Tinted { done: 0 }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

static PENDING: Mutex<Option<HashSet<PathBuf>>> = Mutex::new(None);

// включено ли и лесенка — ставит тема при загрузке, чтобы значки не читали тему ещё раз изнутри вида
// whether it's on and the ladder, set by the theme on load, so icons don't read the theme again from inside a view
static CONF: Mutex<Option<(f32, f32, f32, f32)>> = Mutex::new(None);

// лесенка тонов для акцента: (оттенок, насыщенность, светлота низа, светлота верха)
// prismshell (patch 62): на тёмной теме рисунок — сам акцент: лесенка идёт вокруг светлоты акцента, а не до почти белого (0,95),
// от которого значки выглядели блёклыми и серыми, а не «акцентными» (неко: «значки акцентного цвета»); насыщенность не ниже 0,45
// the ladder of tones for an accent: (hue, saturation, bottom lightness, top lightness)
// prismshell (patch 62): on the dark theme the drawing is the accent itself: the ladder runs around the accent's own lightness
// instead of up to nearly white (0.95), which made icons look pale and grey rather than accent-coloured (neko: "icons in the
// accent colour"); the saturation is at least 0.45
pub fn ladder(accent: Rgba, light: bool) -> (f32, f32, f32, f32) {
    let (h, s, l) = to_hsl(accent);
    if light {
        (h, (s * 0.9).min(0.8), 0.10, 0.52)
    } else {
        // серый акцент остаётся серым: у него нет оттенка, и поднятая насыщенность красила бы значки в красный (оттенок 0)
        // a grey accent stays grey: it has no hue, and a raised saturation would paint the icons red (hue 0)
        let sat = if s < 0.1 { s } else { s.clamp(0.45, 0.9) };
        // светлее, чем было (неко, 15.12: «иконки берут слишком тёмный оттенок»): низ лесенки не темнее 0,45, верх до 0,86
        // lighter than before (neko, 15 Dec: "the icons take too dark a shade"): the ladder's bottom no darker than 0.45, the top
        // up to 0.86 (not white)
        (h, sat, (l - 0.06).clamp(0.45, 0.62), (l + 0.2).clamp(0.76, 0.86))
    }
}

pub fn configure(on: bool, accent: Rgba, light: bool) {
    *CONF.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = on.then(|| ladder(accent, light));
}

pub fn enabled(th: &Theme) -> bool {
    th.b("iconTint", false)
}

fn cache_dir() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell/tint")
}

fn fnv(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

// значок в цвет акцента, если включено и уже готов; иначе — сам путь / the icon in the accent colour if on and ready; otherwise
// the path itself
// лесенка: (оттенок, насыщенность, светлота низа, светлота верха); на тёмной подложке рисунок светлый, на светлой — тёмный
// the ladder: (hue, saturation, bottom lightness, top lightness); on a dark backing the drawing is light, on a light one dark
pub fn icon(path: String) -> String {
    let Some((h, s, l0, l1)) = *CONF.lock().unwrap_or_else(std::sync::PoisonError::into_inner) else { return path };
    let _wake = Tinted::read();
    let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let key = format!("{path}|{mtime}|{h:.0}|{s:.2}|{l0:.2}|{l1:.2}|v2");
    let out = cache_dir().join(format!("{:016x}.png", fnv(&key)));
    if out.exists() {
        return out.to_string_lossy().into_owned();
    }
    {
        let mut p = PENDING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let set = p.get_or_insert_with(HashSet::new);
        if !set.insert(out.clone()) {
            return path;
        }
    }
    let src = path.clone();
    crate::sys::bg(move || {
        let ok = make(Path::new(&src), &out, (h, s, l0, l1));
        if let Ok(mut p) = PENDING.lock() {
            if let Some(set) = p.as_mut() {
                set.remove(&out);
            }
        }
        if ok {
            let mut t = Tinted::write();
            t.done = t.done.wrapping_add(1);
        }
    });
    path
}

// пиксели значка RGBA SIDE×SIDE / the icon's pixels, RGBA SIDE×SIDE
fn pixels(src: &Path) -> Option<Vec<u8>> {
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "svg" | "svgz" => {
            let data = std::fs::read(src).ok()?;
            let tree = resvg::usvg::Tree::from_data(&data, &resvg::usvg::Options::default()).ok()?;
            let size = tree.size();
            let k = (SIDE as f32 / size.width()).min(SIDE as f32 / size.height());
            let mut pm = resvg::tiny_skia::Pixmap::new(SIDE, SIDE)?;
            let (dx, dy) = ((SIDE as f32 - size.width() * k) / 2.0, (SIDE as f32 - size.height() * k) / 2.0);
            resvg::render(&tree, resvg::tiny_skia::Transform::from_row(k, 0.0, 0.0, k, dx, dy), &mut pm.as_mut());
            // tiny-skia хранит цвета, умноженные на прозрачность — вернуть обычные / tiny-skia keeps colours premultiplied by
            // alpha: turn them back into plain ones
            let mut px = pm.take();
            for c in px.chunks_exact_mut(4) {
                let a = u32::from(c[3]);
                if a > 0 && a < 255 {
                    for v in &mut c[..3] {
                        *v = (u32::from(*v) * 255 / a).min(255) as u8;
                    }
                }
            }
            Some(px)
        }
        "png" => {
            let f = std::fs::File::open(src).ok()?;
            let mut dec = png::Decoder::new(std::io::BufReader::new(f));
            dec.set_transformations(png::Transformations::normalize_to_color8());
            let mut reader = dec.read_info().ok()?;
            let mut buf = vec![0; reader.output_buffer_size()?];
            let info = reader.next_frame(&mut buf).ok()?;
            let (w, h) = (info.width as usize, info.height as usize);
            let rgba: Vec<u8> = match info.color_type {
                png::ColorType::Rgba => buf[..w * h * 4].to_vec(),
                png::ColorType::Rgb => buf[..w * h * 3].chunks_exact(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
                png::ColorType::GrayscaleAlpha => buf[..w * h * 2].chunks_exact(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
                png::ColorType::Grayscale => buf[..w * h].iter().flat_map(|&g| [g, g, g, 255]).collect(),
                png::ColorType::Indexed => return None,
            };
            Some(scale(&rgba, w, h))
        }
        _ => None,
    }
}

// уменьшить или увеличить до SIDE×SIDE ближайшими точками, по центру с сохранением пропорций / resize to SIDE×SIDE by the
// nearest points, centred, keeping proportions
fn scale(src: &[u8], w: usize, h: usize) -> Vec<u8> {
    let side = SIDE as usize;
    let k = (side as f32 / w as f32).min(side as f32 / h as f32);
    let (nw, nh) = ((w as f32 * k).round() as usize, (h as f32 * k).round() as usize);
    let (ox, oy) = ((side - nw.min(side)) / 2, (side - nh.min(side)) / 2);
    let mut out = vec![0u8; side * side * 4];
    for y in 0..nh.min(side) {
        let sy = ((y as f32 + 0.5) / k) as usize;
        for x in 0..nw.min(side) {
            let sx = ((x as f32 + 0.5) / k) as usize;
            let si = (sy.min(h - 1) * w + sx.min(w - 1)) * 4;
            let di = ((y + oy) * side + x + ox) * 4;
            out[di..di + 4].copy_from_slice(&src[si..si + 4]);
        }
    }
    out
}

pub(crate) fn tint_pixels(px: &mut [u8], (h, s, l0, l1): (f32, f32, f32, f32)) {
    let lum = |c: &[u8]| (0.2126 * f32::from(c[0]) + 0.7152 * f32::from(c[1]) + 0.0722 * f32::from(c[2])) / 255.0;
    // растянуть яркость на всю лесенку: берём края по видимым точкам (без 2 % самых крайних, чтобы одна точка не решала всё)
    // stretch the brightness over the whole ladder: the ends come from visible points (without the outermost 2 %, so one point
    // doesn't decide everything)
    let mut seen: Vec<f32> = px.chunks_exact(4).filter(|c| c[3] > 40).map(lum).collect();
    if seen.is_empty() {
        return;
    }
    seen.sort_by(|a, b| a.total_cmp(b));
    let lo = seen[seen.len() / 50];
    let hi = seen[seen.len() - 1 - seen.len() / 50];
    let span = hi - lo;
    for c in px.chunks_exact_mut(4) {
        if c[3] == 0 {
            continue;
        }
        // почти одноцветный значок — середина лесенки, иначе растянутая яркость / a nearly one-colour icon: the ladder's
        // middle, otherwise the stretched brightness
        let t = if span < 0.08 { 0.6 } else { ((lum(c) - lo) / span).clamp(0.0, 1.0) };
        let Rgba(r, g, b, _) = from_hsl(h, s, l0 + (l1 - l0) * t);
        c[0] = r;
        c[1] = g;
        c[2] = b;
    }
}

fn make(src: &Path, out: &Path, lad: (f32, f32, f32, f32)) -> bool {
    let Some(mut px) = pixels(src) else { return false };
    tint_pixels(&mut px, lad);
    if let Some(d) = out.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = out.with_extension("part");
    let Ok(f) = std::fs::File::create(&tmp) else { return false };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(f), SIDE, SIDE);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let ok = enc.write_header().and_then(|mut w| w.write_image_data(&px)).is_ok();
    ok && std::fs::rename(&tmp, out).is_ok()
}

// для проверки без шелла: `prismshell tint-test <картинка> <выход.png> <акцент #rrggbb>` / for checking without the shell
pub fn test_cli(args: &[String]) -> i32 {
    let (Some(src), Some(out), Some(acc)) = (args.first(), args.get(1), args.get(2)) else { return 2 };
    let Some(a) = Rgba::parse(acc, false) else { return 2 };
    let light = args.get(3).is_some_and(|m| m == "light");
    i32::from(!make(Path::new(src), Path::new(out), ladder(a, light)))
}

#[cfg(test)]
mod ladder_tests {
    use super::*;

    // a grey accent has no hue: its icons stay grey instead of turning red (hue 0)
    #[test]
    fn a_grey_accent_gives_grey_icons_and_a_colourful_one_stays_saturated() {
        let (_, grey_s, _, _) = ladder(Rgba(0xe8, 0xe8, 0xe8, 255), false);
        assert!(grey_s < 0.1, "saturation {grey_s}");

        let (_, violet_s, bottom, top) = ladder(Rgba(0xc7, 0x9b, 0xff, 255), false);
        assert!(violet_s >= 0.45, "saturation {violet_s}");
        assert!(bottom < top && top < 0.9, "bottom {bottom}, top {top}: the drawing never runs up to white");
    }
}
