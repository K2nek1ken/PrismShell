// цвета шелла: «монохром» и адаптивная из обоев (палитра «neko» вырезана 12.11). Адаптивная
// считается так же, как в старом Wallpaper.qml: уменьшенная копия обоев → гистограмма оттенков (насыщенные пиксели и
// центр картинки весят больше) → главный оттенок раскладывается по тонам выбранной схемы (tonal, vibrant, content…).
// Результат — palette.json (его же читают экран входа и старый шелл). Цвета запоминаются для каждых обоев (wallPrefs)
// the shell's colours: "mono" and an adaptive one from the wallpaper (the "neko" palette was cut on 12 Nov).
// The adaptive one is computed like the old Wallpaper.qml did: a scaled-down copy of the wallpaper → a hue histogram
// (saturated pixels and the image centre weigh more) → the main hue spread across the tones of the chosen scheme (tonal,
// vibrant, content…). The result is palette.json (the login screen and the old shell read it too). Colours are remembered per
// wallpaper (wallPrefs)

use std::sync::Mutex;

use serde_json::{Value, json};

use crate::theme::{config_dir, set_setting};

// главные цвета текущих обоев: (оттенок, цвет) — их можно выбрать в настройках / the current wallpaper's main colours: (hue, colour)
static SEEDS: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());

pub fn seeds() -> Vec<(u32, String)> {
    SEEDS.lock().map(|s| s.clone()).unwrap_or_default()
}

// режим цвета: adaptive | mono; старое «neko» (вырезано) читается как mono
// the colour mode: adaptive | mono; the old "neko" (cut) reads as mono
pub fn accent_mode() -> String {
    match raw_accent().as_deref() {
        // «neko» вырезана раньше, «точки» — 14.12 (один свой стиль): обе читаются как монохром / "neko" was cut earlier, "dots" on
        // 14 Dec (one style of our own): both read as mono
        Some("neko" | "dot") => String::from("mono"),
        Some(s) => s.to_string(),
        None => String::from("adaptive"),
    }
}

fn raw_accent() -> Option<String> {
    std::fs::read_to_string(config_dir().join("accent.txt")).map(|s| s.trim().to_string()).ok().filter(|s| !s.is_empty())
}

pub fn wallpaper() -> String {
    std::fs::read_to_string(config_dir().join("wallpaper.txt")).map(|s| s.trim().to_string()).unwrap_or_default()
}

fn hex(h: f32, s: f32, l: f32) -> String {
    let h = h.rem_euclid(360.0);
    let (s, l) = (s.clamp(0.0, 1.0), l.clamp(0.0, 1.0));
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    format!("#{:02x}{:02x}{:02x}", ((r + m) * 255.0).round() as u8, ((g + m) * 255.0).round() as u8, ((b + m) * 255.0).round() as u8)
}

fn mono() -> Value {
    json!({ "name": "mono", "frame": "#141414", "bg": "#e0141414", "surface": "#1f1f1f", "surfaceHi": "#2a2a2a", "line": "#3d3d3d",
            "accent": "#e8e8e8", "accent2": "#b8b8b8", "onAccent": "#161616", "text": "#f2f2f2", "textDim": "#9c9c9c", "danger": "#ff8a80" })
}

// схемы по мотивам Material You (как build() в старом Wallpaper.qml) / schemes after Material You (as build() in the old Wallpaper.qml)
fn build(h: f32, s: f32, h2: f32, scheme: &str) -> Value {
    let base = (s * 0.8).clamp(0.22, 0.6);
    // (насыщенность акцента, свой оттенок акцента, оттенок второго, его насыщенность, окраска фонов, оттенок фонов)
    // (accent saturation, the accent's own hue, the second's hue, its saturation, background tint, background hue)
    let (a, ah, a2h, a2s, n, nh) = match scheme {
        "neutral" => (0.14, h, h + 20.0, 0.10, 0.04, h),
        "vibrant" => (0.78, h, h + 25.0, 0.62, 0.16, h),
        "expressive" => (0.55, h + 240.0, h + 60.0, 0.5, 0.14, h + 15.0),
        "fidelity" => (s.clamp(0.35, 0.85), h, h2, 0.45, 0.10, h),
        "content" => (s.clamp(0.3, 0.75), h, h2, 0.5, 0.12, h),
        "rainbow" => (0.5, h, h + 120.0, 0.5, 0.0, h),
        "fruit" => (0.55, h - 50.0, h + 70.0, 0.55, 0.10, h),
        _ => (base, h, h + 35.0, base * 0.7, 0.12, h),
    };
    json!({
        "name": crate::l10n::t("адаптивная"),
        "frame": hex(nh, n * 0.85, 0.09), "bg": format!("#e0{}", &hex(nh, n * 1.3, 0.10)[1..]),
        "surface": hex(nh, n * 1.1, 0.135), "surfaceHi": hex(nh, n, 0.175), "line": hex(nh, n * 0.85, 0.26),
        "accent": hex(ah, a, 0.80), "accent2": hex(a2h, a2s, 0.76), "onAccent": hex(ah, (a * 0.5).min(0.3), 0.21),
        "text": hex(nh, (n * 2.5).min(0.3), 0.93), "textDim": hex(nh, n, 0.66), "danger": "#ffb4ab",
    })
}

// витрина: палитра схемы по нынешним обоям. Разбор обоев — один раз в фоне (на каждую пару «обои + выбранный оттенок»);
// пока он идёт — None, по готовности тема «трогается», и витрина перерисовывается
// the showcase: a scheme's palette for the current wallpaper. The wallpaper is analysed once in the background (per "wallpaper +
// chosen hue" pair); None while it runs, then the theme is touched and the showcase redraws
#[allow(clippy::type_complexity)]
static SCHEMES: std::sync::Mutex<Option<(String, Option<(f32, f32, f32)>)>> = std::sync::Mutex::new(None);
static SCHEMES_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

// None — ещё считаю; Some(None) — у обоев не нашлось цветов (или обоев нет) / None: still computing; Some(None): the wallpaper
// gave no colours (or there's no wallpaper)
pub fn scheme_preview(scheme: &str) -> Option<Option<Value>> {
    let wall = wallpaper();
    let chosen = crate::theme::setting_num("seedHue", -1.0) as f32;
    let key = format!("{wall}|{chosen}");
    if let Ok(c) = SCHEMES.lock()
        && let Some((k, found)) = c.as_ref()
        && *k == key
    {
        return Some(found.map(|(h, s, h2)| build(h, s, h2, scheme)));
    }
    if !SCHEMES_BUSY.swap(true, std::sync::atomic::Ordering::Relaxed) {
        crate::sys::bg(move || {
            let found = analyse(&still(&wall), chosen);
            if let Ok(mut c) = SCHEMES.lock() {
                *c = Some((key, found));
            }
            SCHEMES_BUSY.store(false, std::sync::atomic::Ordering::Relaxed);
            crate::theme::touch();
        });
    }
    None
}

// превью акцента из обоев: та же схема, главный оттенок — выбранный цвет обоев (насыщенность и второй оттенок — как сейчас);
// None — обои ещё разбираются или цветов нет
// a preview of an accent from the wallpaper: the same scheme with the chosen wallpaper colour as the main hue (the saturation
// and the second hue as now); None while the wallpaper is being analysed or it has no colours
pub fn seed_preview(hue: u32, scheme: &str) -> Option<Value> {
    let found = scheme_preview(scheme)?;
    found.as_ref()?;
    let c = SCHEMES.lock().ok()?;
    let (_, Some((_, s, h2))) = c.as_ref()? else { return None };
    Some(build(hue as f32, *s, *h2, scheme))
}

// неподвижный кадр обоев: картинка сама, у видео и гифок — кадр-постер (делаем ffmpeg, как старый шелл)
// the wallpaper's still frame: the picture itself; video and GIFs get a poster frame (made with ffmpeg, as the old shell did)
pub fn still(path: &str) -> String {
    let s = crate::wallpaper::still(path);
    if !s.is_empty() || path.is_empty() {
        return s;
    }
    use md5::{Digest, Md5};
    let hexs: String = Md5::digest(path.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let home = std::env::var("HOME").unwrap_or_default();
    let poster = format!("{home}/.cache/prismshell/wall-posters/{hexs}.jpg");
    crate::sys::sh(r#"mkdir -p "$(dirname "$2")"; [ -s "$2" ] && exit 0;
        ffmpeg -loglevel error -y -ss 1 -i "$1" -frames:v 1 -q:v 3 -vf "scale=min(2560\,iw):-2" "$2" </dev/null;
        [ -s "$2" ] || ffmpeg -loglevel error -y -i "$1" -frames:v 1 -q:v 3 -vf "scale=min(2560\,iw):-2" "$2" </dev/null"#, &[path, &poster]);
    if std::path::Path::new(&poster).exists() { poster } else { String::new() }
}

// гистограмма оттенков → (главный оттенок, его насыщенность, второй оттенок) / a hue histogram → (main hue, its saturation, the second hue)
fn analyse(path: &str, chosen: f32) -> Option<(f32, f32, f32)> {
    let (w, h) = (64u32, 40u32);
    let px = amane::sample_image(std::path::Path::new(path), w, h)?;
    let mut bins = [0f32; 36];
    let mut sat = [0f32; 36];
    for (i, p) in px.chunks_exact(4).enumerate() {
        let (r, g, b) = (p[0] as f32 / 255.0, p[1] as f32 / 255.0, p[2] as f32 / 255.0);
        let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
        let (l, c) = ((mx + mn) / 2.0, mx - mn);
        if c < 0.04 || !(0.08..=0.95).contains(&l) {
            continue;
        }
        let s = c / (1.0 - (2.0 * l - 1.0).abs()).max(0.0001);
        let mut hh = if mx == r { ((g - b) / c).rem_euclid(6.0) } else if mx == g { (b - r) / c + 2.0 } else { (r - g) / c + 4.0 };
        hh = (hh * 60.0 + 360.0) % 360.0;
        // центр весит больше краёв / the centre weighs more than the edges
        let (x, y) = ((i as u32 % w) as f32, (i as u32 / w) as f32);
        let (dx, dy) = (x / w as f32 - 0.5, y / h as f32 - 0.5);
        let centre = 1.0 + 1.6 * (1.0 - (dx * dx + dy * dy).sqrt() / 0.5).max(0.0);
        let k = ((hh / 10.0) as usize).min(35);
        let wgt = s * (1.0 - (l - 0.5).abs()) * centre;
        bins[k] += wgt;
        sat[k] += s * wgt;
    }
    // до 6 вершин, не ближе 30° / up to 6 peaks, at least 30° apart
    let mut order: Vec<usize> = (0..36).collect();
    order.sort_by(|a, b| bins[*b].partial_cmp(&bins[*a]).unwrap_or(std::cmp::Ordering::Equal));
    let mut peaks: Vec<usize> = Vec::new();
    for k in order {
        if bins[k] <= 0.0 || peaks.len() >= 6 {
            break;
        }
        if peaks.iter().any(|p| (*p as i32 - k as i32).abs().min(36 - (*p as i32 - k as i32).abs()) < 3) {
            continue;
        }
        peaks.push(k);
    }
    if let Ok(mut s) = SEEDS.lock() {
        *s = peaks.iter().map(|k| {
            let ss = sat[*k] / bins[*k];
            ((*k * 10 + 5) as u32, hex((*k * 10 + 5) as f32, ss.clamp(0.35, 0.75), 0.7))
        }).collect();
    }
    let mut best = peaks.first().copied().unwrap_or(0);
    if chosen >= 0.0 {
        best = (((chosen - 5.0) / 10.0).round() as usize).min(35);
    }
    let hmain = (best * 10 + 5) as f32;
    let s = if bins[best] > 0.0 { sat[best] / bins[best] } else { 0.35 };
    let h2 = peaks.iter().find(|k| **k != best).map(|k| (*k * 10 + 5) as f32).unwrap_or(hmain + 60.0);
    Some((hmain, s, h2))
}

// посчитать и записать палитру (в фоне) / compute and write the palette (in the background)
pub fn apply() {
    crate::sys::bg(|| {
        let mode = accent_mode();
        let (scheme, chosen) = {
            let th = <crate::theme::Theme as amane::Service>::read();
            (th.s("scheme"), th.n("seedHue", -1.0) as f32)
        };
        let wall = wallpaper();
        let pal = match mode.as_str() {
            // тема «neko» вырезана (неко: «ни мне, ни кому бы то ни было уже не нужна»); кто её выбирал — получает монохром
            // the "neko" theme is cut (neko: "nobody needs it any more, me included"); whoever had it chosen gets monochrome
            "mono" | "neko" | "dot" => mono(),
            _ => {
                let st = still(&wall);
                match analyse(&st, chosen) {
                    Some((h, s, h2)) => build(h, s, h2, if scheme.is_empty() { "tonal" } else { &scheme }),
                    None => mono(),
                }
            }
        };
        let path = config_dir().join("palette.json");
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, pal.to_string()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
        crate::theme::touch();
        // рамка активного окна в mango — тем же акцентом, полупрозрачно / the active window's border in mango: the same accent, translucent
        if let Some(a) = pal.get("accent").and_then(|v| v.as_str()) {
            let arg = format!("setoption,{},0x{}66", crate::mangodialect::key("focuscolor"), a.trim_start_matches('#'));
            crate::mangoipc::run(&["dispatch", &arg]);
            // папки и файлы nyacoins — той же палитрой (src/nyacoins.rs) / nyacoins folders and files in the same palette
            // (src/nyacoins.rs)
            crate::nyacoins::recolor(pal.clone());
        }
        share_with_greeter(&pal, &wall);
    });
}

// экрану входа — палитра, неподвижный кадр обоев и язык / the login screen gets the palette, the wallpaper's still frame and the language
fn share_with_greeter(pal: &Value, wall: &str) {
    let st = still(wall);
    let lang = <crate::theme::Theme as amane::Service>::read().lang.clone();
    crate::sys::sh(r#"d=/var/lib/nyagreet; [ -w "$d" ] || exit 0; printf "%s" "$1" > "$d/palette.json.tmp" && mv "$d/palette.json.tmp" "$d/palette.json";
        [ -n "$2" ] && [ -f "$2" ] && cp "$2" "$d/wallpaper.tmp" && mv "$d/wallpaper.tmp" "$d/wallpaper"; printf "%s" "$3" > "$d/lang"; chmod a+r "$d"/* 2>/dev/null"#,
        &[&pal.to_string(), &st, &lang]);
}

// палитра «точки» убрана (14.12): у кого она стояла — монохром, и palette.json пересобирается, иначе красный остался бы до
// следующей смены обоев / the "dots" palette is gone (14 Dec): whoever had it gets mono and palette.json is rebuilt, or the red
// would linger until the next wallpaper change
pub fn migrate() {
    if raw_accent().as_deref() == Some("dot") {
        let _ = std::fs::write(config_dir().join("accent.txt"), "mono");
        apply();
    }
}

// режим цвета: adaptive | mono (и запомнить для этих обоев) / the colour mode: adaptive | mono (remembered for this wallpaper)
pub fn set_accent(mode: &str) {
    // монохром ↔ от обоев — тоже кругом (morph.rs) / mono ↔ from the wallpaper, also as a circle (morph.rs)
    if accent_mode() != mode && !crate::morph::busy() {
        let m = mode.to_string();
        crate::morph::run(move || set_accent(&m));
        return;
    }
    let _ = std::fs::write(config_dir().join("accent.txt"), mode);
    remember_wall();
    apply();
}

fn remember_wall() {
    let wall = wallpaper();
    if wall.is_empty() {
        return;
    }
    let (mut all, seed, scheme) = {
        let th = <crate::theme::Theme as amane::Service>::read();
        (th.settings.get("wallPrefs").cloned().unwrap_or_else(|| json!({})), th.n("seedHue", -1.0), th.s("scheme"))
    };
    if !all.is_object() {
        all = json!({});
    }
    all[&wall] = json!({ "accent": accent_mode(), "seedHue": seed, "scheme": if scheme.is_empty() { "tonal".to_string() } else { scheme } });
    set_setting("wallPrefs", all);
}

// новые обои: свои цвета (если уже выбирали) или «авто» / a new wallpaper: its own colours (if chosen before) or "auto"
pub fn set_wallpaper(path: &str) {
    let _ = std::fs::write(config_dir().join("wallpaper.txt"), path);
    let prefs = <crate::theme::Theme as amane::Service>::read().settings.get("wallPrefs").and_then(|p| p.get(path)).cloned();
    match prefs {
        Some(p) => {
            if let Some(a) = p.get("accent").and_then(|v| v.as_str()) {
                let _ = std::fs::write(config_dir().join("accent.txt"), a);
            }
            crate::theme::set_setting_now("seedHue", p.get("seedHue").cloned().unwrap_or(json!(-1)));
            if let Some(s) = p.get("scheme") {
                crate::theme::set_setting_now("scheme", s.clone());
            }
        }
        None => crate::theme::set_setting_now("seedHue", json!(-1)),
    }
    apply();
}

// схема и выбранный цвет — пересчитать и запомнить / the scheme and the chosen colour: recompute and remember
pub fn on_setting(key: &str) {
    if key == "scheme" || key == "seedHue" {
        remember_wall();
        apply();
    }
}

// при старте: если палитры ещё нет — посчитать; главные цвета обоев — для настроек
// at start: if there's no palette yet, compute it; the wallpaper's main colours, for the settings
pub fn start() {
    crate::sys::bg(|| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        let missing = !config_dir().join("palette.json").exists();
        // кто сидел на вырезанной теме «neko» — один раз переводим на монохром и пересчитываем palette.json (иначе
        // старые неко-цвета остались бы в нём навсегда) / whoever was on the cut "neko" theme is moved to monochrome once and
        // palette.json is recomputed (otherwise the old neko colours would stay in it for good)
        let was_neko = raw_accent().as_deref() == Some("neko");
        if was_neko {
            let _ = std::fs::write(config_dir().join("accent.txt"), "mono");
        }
        if missing || was_neko {
            apply();
        } else {
            crate::nyacoins::start();
            if accent_mode() == "adaptive" {
                let chosen = <crate::theme::Theme as amane::Service>::read().n("seedHue", -1.0) as f32;
                let _ = analyse(&still(&wallpaper()), chosen);
            }
        }
    });
}
