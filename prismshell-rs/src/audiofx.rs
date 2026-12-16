// Звук для приложения «Музыка» (неко, 13.11: «там просто куча пустого пространства, а по факту можно добавить разные настройки
// звука и возможностей PulseAudio/PipeWire»): формат потока MPD, выравнивание громкости (ReplayGain), баланс лево/право и таймер
// сна. MPD спрашиваем напрямую по его протоколу (mpc не отдаёт формат и ReplayGain), баланс — каналами через pactl, и он хранится
// в настройках, чтобы любая смена громкости (ползунки шелла) его не сбрасывала.
// Sound for the "Music" app (neko, 13 Nov: "there's just a heap of empty space, and in fact you can add various sound settings
// and PulseAudio/PipeWire features"): MPD's stream format, loudness levelling (ReplayGain), the left/right balance and a sleep
// timer. MPD is asked directly over its protocol (mpc gives neither the format nor ReplayGain), the balance goes per channel via
// pactl and is kept in the settings, so no volume change (the shell's sliders) resets it.

use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use amane::Service;

use crate::sys::{self, bg};

#[derive(Clone, Default, PartialEq, Debug)]
pub struct Format {
    pub rate: u32,
    // разрядность как у MPD: 16, 24, 32 или f (с плавающей точкой) / the bit depth as MPD says it: 16, 24, 32 or f (float)
    pub bits: String,
    pub channels: u32,
    pub kbps: u32,
}

pub struct Fx {
    pub format: Format,
    // off | track | album | auto
    pub replay_gain: String,
    pub sleep_at: Option<Instant>,
    pub sleep_track: bool,
    next: Instant,
}

// окно «Музыка» открыто и что-то из этого показывает — опрашиваем; иначе молчим / the "Music" window is open and shows some of
// this: poll; otherwise stay quiet
static WANT: Mutex<Option<Instant>> = Mutex::new(None);

pub fn want() {
    *WANT.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Instant::now());
}

fn wanted() -> bool {
    WANT.lock().ok().and_then(|w| *w).is_some_and(|t| t.elapsed() < Duration::from_secs(3))
}

// для снимков: выдуманный поток / for screenshots: a made-up stream
pub fn demo() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PRISM_DEMO_MUSIC").is_ok_and(|v| !v.is_empty() && v != "0"))
}

impl Service for Fx {
    fn new() -> Self {
        let mut f = Fx { format: Format::default(), replay_gain: String::from("off"), sleep_at: None, sleep_track: false, next: Instant::now() };
        if demo() {
            f.format = Format { rate: 44100, bits: "24".into(), channels: 2, kbps: 912 };
            f.replay_gain = "album".into();
            f.next = sys::far_future();
        }
        f
    }

    fn interval() -> Duration {
        Duration::from_millis(1000)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        let mut changed = false;
        // таймер сна: время вышло — пауза / the sleep timer: time's up, pause
        if self.sleep_at.is_some_and(|t| now >= t) {
            self.sleep_at = None;
            sys::spawn(&["mpc", "-q", "pause"]);
            changed = true;
        }
        if self.sleep_at.is_some() {
            changed = true;
        }
        if now >= self.next && wanted() {
            self.next = now + Duration::from_secs(2);
            static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            sys::bg_once(&BUSY, poll);
        }
        changed
    }
}

// один запрос к MPD по его протоколу; ответ — пары «ключ: значение» / one request to MPD over its protocol; the answer is
// "key: value" pairs
pub fn mpd_query(cmd: &str) -> Option<Vec<(String, String)>> {
    let host = std::env::var("MPD_HOST").unwrap_or_else(|_| String::from("localhost"));
    // MPD_HOST бывает «пароль@хост» / MPD_HOST can be "password@host"
    let (pw, host) = match host.split_once('@') { Some((p, h)) => (Some(p.to_string()), h.to_string()), None => (None, host) };
    let port = std::env::var("MPD_PORT").ok().and_then(|p| p.parse::<u16>().ok()).unwrap_or(6600);
    let addr = std::net::ToSocketAddrs::to_socket_addrs(&(host.as_str(), port)).ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(400)).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
    let mut r = BufReader::new(s.try_clone().ok()?);
    let mut line = String::new();
    r.read_line(&mut line).ok()?;
    if !line.starts_with("OK MPD") {
        return None;
    }
    let mut send = |c: &str| -> Option<Vec<(String, String)>> {
        s.write_all(format!("{c}\n").as_bytes()).ok()?;
        let mut out = Vec::new();
        loop {
            let mut l = String::new();
            if r.read_line(&mut l).ok()? == 0 {
                return None;
            }
            let l = l.trim_end();
            if l == "OK" {
                return Some(out);
            }
            if l.starts_with("ACK") {
                return None;
            }
            if let Some((k, v)) = l.split_once(": ") {
                out.push((k.to_string(), v.to_string()));
            }
        }
    };
    if let Some(p) = pw {
        send(&format!("password \"{}\"", p.replace('"', "")))?;
    }
    send(cmd)
}

fn poll() {
    if demo() {
        return;
    }
    let st = mpd_query("status").unwrap_or_default();
    let get = |k: &str| st.iter().find(|(kk, _)| kk == k).map(|(_, v)| v.clone()).unwrap_or_default();
    // audio: 44100:24:2
    let audio = get("audio");
    let mut it = audio.split(':');
    let format = Format {
        rate: it.next().and_then(|x| x.parse().ok()).unwrap_or(0),
        bits: it.next().unwrap_or("").to_string(),
        channels: it.next().and_then(|x| x.parse().ok()).unwrap_or(0),
        kbps: get("bitrate").parse().unwrap_or(0),
    };
    let rg = mpd_query("replay_gain_status").and_then(|v| v.into_iter().find(|(k, _)| k == "replay_gain_mode").map(|(_, v)| v))
        .unwrap_or_else(|| String::from("off"));
    let mut f = Fx::write();
    if f.format == format && f.replay_gain == rg {
        f.quiet();
        return;
    }
    f.format = format;
    f.replay_gain = rg;
}

pub fn set_replay_gain(mode: &str) {
    Fx::write().replay_gain = mode.to_string();
    if demo() {
        return;
    }
    let m = mode.to_string();
    bg(move || {
        mpd_query(&format!("replay_gain_mode {m}"));
        poll();
    });
}

// таймер сна: через столько минут (None — выключить) / the sleep timer: in this many minutes (None switches it off)
pub fn sleep_in(min: Option<u32>) {
    let mut f = Fx::write();
    if f.sleep_track {
        f.sleep_track = false;
        sys::spawn(&["mpc", "-q", "single", "off"]);
    }
    f.sleep_at = min.map(|m| Instant::now() + Duration::from_secs(u64::from(m) * 60));
}

// остановиться в конце трека: одноразовый «single» у MPD (с 0.21) / stop at the end of the track: MPD's one-shot "single" (0.21+)
pub fn sleep_end_of_track() {
    let mut f = Fx::write();
    f.sleep_at = None;
    f.sleep_track = true;
    sys::spawn(&["mpc", "-q", "single", "once"]);
}

// ─── баланс / the balance ───

// −100 (всё влево) … 100 (всё вправо) / −100 (all left) … 100 (all right)
pub fn balance() -> f32 {
    crate::theme::setting_num("audioBalance", 0.0).clamp(-100.0, 100.0) as f32
}

// громкость v на устройство name с учётом баланса: дальний от «перекоса» канал тише / the volume v onto the device name with the
// balance: the channel away from the "tilt" is quieter
pub fn volume_args(name: &str, v: u8) -> Vec<String> {
    let b = balance() / 100.0;
    if b.abs() < 0.01 {
        return vec!["pactl".into(), "set-sink-volume".into(), name.into(), format!("{v}%")];
    }
    let v = f32::from(v);
    let (l, r) = (v * (1.0 - b.max(0.0)), v * (1.0 + b.min(0.0)));
    vec!["pactl".into(), "set-sink-volume".into(), name.into(), format!("{}%", l.round() as u32), format!("{}%", r.round() as u32)]
}

pub fn set_balance(b: f32) {
    crate::theme::set_setting("audioBalance", serde_json::json!(b.round() as i64));
    let (name, vol) = {
        let s = crate::sound::Sound::read();
        let v = s.sinks.iter().find(|d| d.name == s.default_sink).map(|d| d.volume).unwrap_or(0);
        (s.default_sink.clone(), v)
    };
    if name.is_empty() || sys::demo_devices() {
        return;
    }
    let args = volume_args(&name, vol);
    bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        sys::run(&refs);
    });
}

// «FLAC · 44.1 кГц · 24 бит · 912 кбит/с» / "FLAC · 44.1 kHz · 24 bit · 912 kbit/s"
pub fn format_line(file: &str, f: &Format) -> String {
    use crate::l10n::t;
    let mut parts: Vec<String> = Vec::new();
    if let Some(ext) = file.rsplit_once('.').map(|(_, e)| e.to_uppercase()).filter(|e| e.len() <= 5) {
        parts.push(ext);
    }
    if f.rate > 0 {
        let khz = f.rate as f32 / 1000.0;
        parts.push(if (khz - khz.round()).abs() < 0.05 { format!("{} {}", khz.round(), t("кГц")) } else { format!("{khz:.1} {}", t("кГц")) });
    }
    match f.bits.as_str() {
        "" => {}
        "f" => parts.push(format!("32 {} float", t("бит"))),
        b => parts.push(format!("{b} {}", t("бит"))),
    }
    if f.kbps > 0 {
        parts.push(format!("{} {}", f.kbps, t("кбит/с")));
    }
    parts.join(" · ")
}
