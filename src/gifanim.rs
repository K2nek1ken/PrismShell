// гифки, которые двигаются (меню приложений, виджет «картинка», обои — ROADMAP: «гифка пока первым кадром»). Свой разбор GIF
// (LZW, прозрачность, способы смены кадра, чересстрочность), без новых зависимостей: кадры собираются на холсте и
// раскладываются в PNG в ~/.cache/prismshell/gif/, а показывается тот, чья очередь по времени. Перерисовка — от сервиса GifTick:
// он отмечает изменение только когда у какой-нибудь видимой гифки сменился кадр, а не 60 раз в секунду
// GIFs that move (the app menu, the "image" widget, wallpapers: ROADMAP: "a GIF shows its first frame for now"). Our own GIF
// reading (LZW, transparency, disposal, interlacing), without new dependencies: frames are put together on a canvas and laid out
// as PNGs in ~/.cache/prismshell/gif/, and the one whose turn it is shows. Redrawing comes from the GifTick service: it marks a
// change only when some visible GIF switched frames, not 60 times a second

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use amane::Service;
use md5::Digest;

// кадров не больше — длинные гифки обрезаются (каждый кадр — картинка в памяти) / no more frames than this: long GIFs are cut
// (each frame is a picture in memory)
const MAX_FRAMES: usize = 240;

enum Entry {
    Loading,
    Ready { frames: Vec<(String, u32)>, total: u32 },
    Failed,
}

static STATE: Mutex<Option<HashMap<String, Entry>>> = Mutex::new(None);
// видимые сейчас гифки: путь → когда спрашивали и какой кадр показан / the GIFs visible now: path → when asked and which frame
static SEEN: Mutex<Option<HashMap<String, (Instant, usize)>>> = Mutex::new(None);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

pub fn is_gif(path: &str) -> bool {
    path.to_lowercase().ends_with(".gif")
}

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn index_at(frames: &[(String, u32)], total: u32, t: u64) -> usize {
    if frames.is_empty() || total == 0 {
        return 0;
    }
    let mut m = (t % u64::from(total)) as u32;
    for (i, (_, d)) in frames.iter().enumerate() {
        if m < *d {
            return i;
        }
        m -= d;
    }
    frames.len() - 1
}

// кадр, который сейчас показывать (путь к PNG); не гифка или ещё не готова — None (показывай как обычно)
// the frame to show now (a path to a PNG); not a GIF or not ready yet: None (show it as usual)
pub fn frame(path: &str) -> Option<String> {
    if !is_gif(path) {
        return None;
    }
    play(path, decode_to_files)
}

// папка готовых кадров (001.jpg, 002.jpg…) как анимация с ровным шагом — превью видео в выборе обоев (videowall.rs)
// a folder of ready frames (001.jpg, 002.jpg…) as an animation with an even step: the video preview in the wallpaper picker
// (videowall.rs)
pub fn sequence(dir: &str) -> Option<String> {
    play(dir, frames_in_dir)
}

// кадр, который будет следующим, — чтобы загрузить его заранее / the frame that comes next, to load it ahead of time
pub fn sequence_next(dir: &str) -> Option<String> {
    let st = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    match st.as_ref()?.get(dir)? {
        Entry::Ready { frames, total } => frames.get(index_at(frames, *total, now_ms() + u64::from(SEQ_STEP_MS))).map(|(f, _)| f.clone()),
        _ => None,
    }
}

// шаг кадров в папке, мс (30 кадров в секунду) / the frame step in a folder, ms (30 frames per second)
pub const SEQ_STEP_MS: u32 = 33;
const SEQ_MAX_FRAMES: usize = 1800;

fn frames_in_dir(dir: &str) -> Option<(Vec<(String, u32)>, u32)> {
    let mut files: Vec<String> = std::fs::read_dir(dir).ok()?.flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("jpg")))
        .map(|p| p.to_string_lossy().into_owned()).collect();
    files.sort();
    // минута при 30 к/с — потолок полного превью видеообоев / a minute at 30 fps: the full video-wallpaper preview's ceiling
    files.truncate(SEQ_MAX_FRAMES);
    let total = files.len() as u32 * SEQ_STEP_MS;
    Some((files.into_iter().map(|f| (f, SEQ_STEP_MS)).collect(), total))
}

// общий ход: первый раз — разложить кадры в фоне, дальше — кадр по времени / the shared flow: the first time lay the frames out
// in the background, after that the frame by time
fn play(path: &str, load: fn(&str) -> Option<(Vec<(String, u32)>, u32)>) -> Option<String> {
    // подписка на смену кадров / a subscription to frame changes
    drop(GifTick::read());
    let mut st = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = st.get_or_insert_with(HashMap::new);
    match map.get(path) {
        None => {
            map.insert(path.to_string(), Entry::Loading);
            let p = path.to_string();
            std::thread::spawn(move || {
                let e = match load(&p) {
                    Some((frames, total)) if !frames.is_empty() => Entry::Ready { frames, total },
                    _ => Entry::Failed,
                };
                STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new).insert(p, e);
            });
            None
        }
        Some(Entry::Loading) | Some(Entry::Failed) => None,
        Some(Entry::Ready { frames, total }) => {
            let i = index_at(frames, *total, now_ms());
            let out = frames.get(i).map(|(f, _)| f.clone());
            SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner).get_or_insert_with(HashMap::new)
                .insert(path.to_string(), (Instant::now(), i));
            out
        }
    }
}

// первый кадр (для стоящей картинки, когда постера нет) / the first frame (for a still picture when there's no poster)
pub fn first(path: &str) -> Option<String> {
    if !is_gif(path) {
        return None;
    }
    let ready = STATE.lock().ok().and_then(|st| st.as_ref().and_then(|m| match m.get(path) {
        Some(Entry::Ready { frames, .. }) => frames.first().map(|(f, _)| f.clone()),
        _ => None,
    }));
    ready.or_else(|| {
        // ещё не разложена — запустить разбор / not laid out yet: start reading it
        let _ = frame(path);
        None
    })
}

// сервис-«тикалка»: изменение — только когда у видимой гифки сменился кадр / the "ticker" service: a change only when a visible
// GIF switched frames
#[derive(Default)]
pub struct GifTick;

impl Service for GifTick {
    fn new() -> Self {
        GifTick
    }
    fn interval() -> Duration {
        Duration::from_millis(20)
    }
    fn update(&mut self) -> bool {
        let t = now_ms();
        let st = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(map) = st.as_ref() else { return false };
        let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let Some(seen) = seen.as_mut() else { return false };
        // давно не показывали — больше не следим / not shown for a while: stop watching
        seen.retain(|_, (at, _)| at.elapsed() < Duration::from_secs(2));
        seen.iter().any(|(p, (_, i))| match map.get(p) {
            Some(Entry::Ready { frames, total }) => index_at(frames, *total, t) != *i,
            _ => false,
        })
    }
}

// ─── разбор GIF / reading a GIF ───

struct Frame {
    rgba: Vec<u8>,
    delay: u32,
}

fn decode_to_files(path: &str) -> Option<(Vec<(String, u32)>, u32)> {
    let bytes = std::fs::read(path).ok()?;
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let key: String = md5::Md5::digest(format!("{path}|{mtime}").as_bytes()).iter().take(8).map(|b| format!("{b:02x}")).collect();
    let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell/gif").join(&key);
    let (w, h, frames) = decode(&bytes)?;
    let _ = std::fs::create_dir_all(&dir);
    let mut out = Vec::new();
    let mut total = 0u32;
    for (i, f) in frames.iter().enumerate() {
        let file = dir.join(format!("{i:03}.png"));
        if !file.exists() {
            let fh = std::fs::File::create(&file).ok()?;
            let mut enc = png::Encoder::new(std::io::BufWriter::new(fh), w as u32, h as u32);
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            let mut wr = enc.write_header().ok()?;
            wr.write_image_data(&f.rgba).ok()?;
        }
        out.push((file.to_string_lossy().into_owned(), f.delay));
        total += f.delay;
    }
    Some((out, total))
}

// GIF → (ширина, высота, готовые кадры на холсте) / GIF → (width, height, finished frames on the canvas)
fn decode(b: &[u8]) -> Option<(usize, usize, Vec<Frame>)> {
    if b.len() < 13 || !(b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a")) {
        return None;
    }
    let w = u16::from_le_bytes([b[6], b[7]]) as usize;
    let h = u16::from_le_bytes([b[8], b[9]]) as usize;
    if w == 0 || h == 0 || w * h > 4096 * 4096 {
        return None;
    }
    let flags = b[10];
    let mut p = 13;
    let mut global: Vec<[u8; 3]> = Vec::new();
    if flags & 0x80 != 0 {
        let n = 2usize << (flags & 7);
        global = (0..n).map(|i| [b[p + i * 3], b[p + i * 3 + 1], b[p + i * 3 + 2]]).collect();
        p += n * 3;
    }
    let mut canvas = vec![0u8; w * h * 4];
    let mut frames = Vec::new();
    // и по памяти: все кадры вместе не больше ~192 МБ / and by memory: all frames together no more than ~192 MB
    let max_frames = MAX_FRAMES.min((192 * 1024 * 1024 / (w * h * 4)).max(1));
    let (mut delay, mut transp, mut disposal) = (100u32, None::<u8>, 0u8);
    while p < b.len() && frames.len() < max_frames {
        match b[p] {
            0x21 => {
                let label = *b.get(p + 1)?;
                p += 2;
                if label == 0xF9 && b.get(p) == Some(&4) {
                    let pf = b[p + 1];
                    disposal = (pf >> 2) & 7;
                    let d = u16::from_le_bytes([b[p + 2], b[p + 3]]) as u32;
                    // 0 и 1 сотых браузеры показывают как 0.1 с / 0 and 1 hundredths browsers show as 0.1 s
                    delay = if d <= 1 { 100 } else { d * 10 };
                    transp = (pf & 1 != 0).then_some(b[p + 4]);
                }
                // подблоки до нулевого / sub-blocks up to the zero one
                while p < b.len() && b[p] != 0 {
                    p += b[p] as usize + 1;
                }
                p += 1;
            }
            0x2C => {
                let rd = |i: usize| u16::from_le_bytes([b[p + i], b[p + i + 1]]) as usize;
                let (fx, fy, fw, fh) = (rd(1), rd(3), rd(5), rd(7));
                let f = *b.get(p + 9)?;
                p += 10;
                let mut table = global.clone();
                if f & 0x80 != 0 {
                    let n = 2usize << (f & 7);
                    table = (0..n).map(|i| [b[p + i * 3], b[p + i * 3 + 1], b[p + i * 3 + 2]]).collect();
                    p += n * 3;
                }
                let interlaced = f & 0x40 != 0;
                let min_code = *b.get(p)?;
                p += 1;
                let mut data = Vec::new();
                while p < b.len() && b[p] != 0 {
                    let n = b[p] as usize;
                    data.extend_from_slice(b.get(p + 1..p + 1 + n)?);
                    p += n + 1;
                }
                p += 1;
                let idx = lzw(&data, min_code, fw * fh);
                let before = if disposal == 3 { Some(canvas.clone()) } else { None };
                // строки чересстрочной картинки идут в порядке 0,8,… 4,… 2,… 1,… / an interlaced picture's rows come in the order
                // 0,8,… 4,… 2,… 1,…
                let rows: Vec<usize> = if interlaced {
                    (0..fh).step_by(8).chain((4..fh).step_by(8)).chain((2..fh).step_by(4)).chain((1..fh).step_by(2)).collect()
                } else {
                    (0..fh).collect()
                };
                for (k, &ry) in rows.iter().enumerate() {
                    for x in 0..fw {
                        let Some(&ci) = idx.get(k * fw + x) else { break };
                        if Some(ci) == transp {
                            continue;
                        }
                        let (cx, cy) = (fx + x, fy + ry);
                        if cx >= w || cy >= h {
                            continue;
                        }
                        let c = table.get(ci as usize).copied().unwrap_or([0, 0, 0]);
                        let o = (cy * w + cx) * 4;
                        canvas[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                frames.push(Frame { rgba: canvas.clone(), delay });
                // что делать с кадром перед следующим: 2 — стереть его место, 3 — вернуть как было / what to do with the frame
                // before the next: 2 clears its area, 3 restores how it was
                match disposal {
                    2 => {
                        for y in fy..(fy + fh).min(h) {
                            for x in fx..(fx + fw).min(w) {
                                let o = (y * w + x) * 4;
                                canvas[o..o + 4].copy_from_slice(&[0, 0, 0, 0]);
                            }
                        }
                    }
                    3 => {
                        if let Some(prev) = before {
                            canvas = prev;
                        }
                    }
                    _ => {}
                }
                delay = 100;
                transp = None;
                disposal = 0;
            }
            0x3B => break,
            _ => break,
        }
    }
    (!frames.is_empty()).then_some((w, h, frames))
}

// распаковка LZW с переменной длиной кода / LZW decoding with a variable code length
fn lzw(data: &[u8], min_code: u8, want: usize) -> Vec<u8> {
    let min_code = min_code.clamp(2, 11) as u32;
    let clear = 1u32 << min_code;
    let end = clear + 1;
    let mut size = min_code + 1;
    let mut dict: Vec<(u32, u8)> = Vec::with_capacity(4096); // (префикс, последний байт) / (prefix, last byte)
    let reset = |dict: &mut Vec<(u32, u8)>| {
        dict.clear();
        for i in 0..clear {
            dict.push((u32::MAX, i as u8));
        }
        dict.push((u32::MAX, 0));
        dict.push((u32::MAX, 0));
    };
    reset(&mut dict);
    let mut out = Vec::with_capacity(want);
    let (mut acc, mut bits, mut pos) = (0u32, 0u32, 0usize);
    let mut prev: Option<u32> = None;
    let mut buf: Vec<u8> = Vec::new();
    let expand = |code: u32, dict: &Vec<(u32, u8)>, buf: &mut Vec<u8>| {
        buf.clear();
        let mut c = code;
        while c != u32::MAX && (c as usize) < dict.len() && buf.len() < 4096 {
            let (p, b) = dict[c as usize];
            buf.push(b);
            c = p;
        }
        buf.reverse();
    };
    loop {
        while bits < size {
            if pos >= data.len() {
                return out;
            }
            acc |= u32::from(data[pos]) << bits;
            pos += 1;
            bits += 8;
        }
        let code = acc & ((1 << size) - 1);
        acc >>= size;
        bits -= size;
        if code == clear {
            reset(&mut dict);
            size = min_code + 1;
            prev = None;
            continue;
        }
        if code == end || out.len() >= want {
            return out;
        }
        match prev {
            None => {
                expand(code, &dict, &mut buf);
                out.extend_from_slice(&buf);
            }
            Some(pc) => {
                if (code as usize) < dict.len() {
                    expand(code, &dict, &mut buf);
                    let first = buf.first().copied().unwrap_or(0);
                    out.extend_from_slice(&buf);
                    if dict.len() < 4096 {
                        dict.push((pc, first));
                    }
                } else {
                    // код, которого ещё нет: прошлое + его первая буква / a code that doesn't exist yet: the previous plus its
                    // first letter
                    expand(pc, &dict, &mut buf);
                    let first = buf.first().copied().unwrap_or(0);
                    buf.push(first);
                    out.extend_from_slice(&buf);
                    if dict.len() < 4096 {
                        dict.push((pc, first));
                    }
                }
            }
        }
        if dict.len() == (1 << size) as usize && size < 12 {
            size += 1;
        }
        prev = Some(code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // крошечная гифка 3×1 из двух кадров (красный → синий), собранная вручную / a tiny hand-built 3×1 GIF of two frames
    // (red → blue)
    #[test]
    fn decodes_two_frames() {
        let mut g: Vec<u8> = b"GIF89a".to_vec();
        g.extend_from_slice(&[3, 0, 1, 0, 0x80, 0, 0]); // 3×1, глобальная палитра из 2 цветов / a 2-colour global table
        g.extend_from_slice(&[255, 0, 0, 0, 0, 255]); // красный, синий / red, blue
        for colour in [0u8, 1u8] {
            g.extend_from_slice(&[0x21, 0xF9, 4, 0, 5, 0, 0, 0]); // задержка 50 мс / a 50 ms delay
            g.extend_from_slice(&[0x2C, 0, 0, 0, 0, 3, 0, 1, 0, 0]);
            // LZW, мин. код 2: clear(4), три пикселя, end(5); коды по 3 бита / LZW, min code 2: clear(4), three pixels, end(5);
            // 3-bit codes
            let codes = [4u32, u32::from(colour), u32::from(colour), u32::from(colour), 5];
            let (mut acc, mut bits, mut bytes) = (0u32, 0u32, Vec::new());
            let mut size = 3;
            let mut dict = 6u32;
            for (i, c) in codes.iter().enumerate() {
                acc |= c << bits;
                bits += size;
                while bits >= 8 {
                    bytes.push((acc & 0xFF) as u8);
                    acc >>= 8;
                    bits -= 8;
                }
                if i >= 2 && *c != 5 {
                    dict += 1;
                    if dict == (1 << size) && size < 12 {
                        size += 1;
                    }
                }
            }
            if bits > 0 {
                bytes.push(acc as u8);
            }
            g.push(2);
            g.push(bytes.len() as u8);
            g.extend_from_slice(&bytes);
            g.push(0);
        }
        g.push(0x3B);
        let (w, h, frames) = decode(&g).unwrap_or((0, 0, vec![]));
        assert_eq!((w, h, frames.len()), (3, 1, 2));
        assert_eq!(&frames[0].rgba[0..4], &[255, 0, 0, 255]);
        assert_eq!(&frames[1].rgba[8..12], &[0, 0, 255, 255]);
        assert_eq!(frames[0].delay, 50);
    }
}
