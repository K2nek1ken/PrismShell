// живые обои — само видео (неко, список: «видеообои»). Играет mpvpaper — mpv на слое обоев: аппаратное декодирование
// (VA-API на Intel) без копий кадров через процессор, чего своим декодером через ffmpeg не добиться. Шелл им управляет:
// по процессу на экран, без звука, по кругу, с обрезкой краёв (panscan), пауза и продолжение — через сокет mpv (JSON IPC).
// Пока видео не пошло, виден кадр-постер (palette.rs); пошло — окно обоев шелла встаёт поверх плеера (новая поверхность,
// Аманэ «raise») и постер плавно гаснет, а частицы и виджеты заднего плана остаются над видео. Пауза, как у старого шелла:
// всегда на блокировке, в полноэкранном окне и (по умолчанию) пока на странице есть окна — стол почти не виден, а видео
// тратит батарею. Нет mpvpaper или он упал три раза подряд — остаётся постер, в настройках об этом строка. Плеер умирает
// вместе с шеллом (PR_SET_PDEATHSIG), а оставшиеся от прошлого запуска гасятся при старте
// live wallpaper, the video itself (neko's list: "video wallpapers"). mpvpaper plays it: mpv on the wallpaper layer, with
// hardware decoding (VA-API on Intel) and no frame copies through the CPU, which our own ffmpeg decoder couldn't match. The
// shell drives it: one process per screen, muted, looping, edges cropped (panscan), pause and resume over mpv's socket (JSON
// IPC). Until the video runs the poster frame shows (palette.rs); once it runs, the shell's wallpaper window goes above the
// player (a fresh surface, Amane's "raise") and the poster fades out, while particles and background widgets stay above the
// video. Paused as in the old shell: always on the lock screen, under a fullscreen window and (by default) while the page has
// windows: the desktop is barely visible and video costs battery. No mpvpaper, or it died three times in a row: the poster
// stays, with a line about it in the settings. The player dies with the shell (PR_SET_PDEATHSIG), and leftovers from a previous
// run are stopped on start

use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use amane::{Animation, Easing, Service};
use serde_json::{Value, json};

const TICK: Duration = Duration::from_millis(500);
const MAX_FAILS: u32 = 3;

pub fn is_video(path: &str) -> bool {
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "mp4" | "webm" | "mkv" | "mov" | "m4v" | "avi")
}

pub fn have_player() -> bool {
    static HAS: OnceLock<bool> = OnceLock::new();
    *HAS.get_or_init(|| crate::sys::run(&["sh", "-c", "command -v mpvpaper"]).ok)
}

fn enabled() -> bool {
    crate::theme::setting_bool("liveWall", true)
}

// почему видео не играет — для строки в настройках (None — всё в порядке или обои не видео) / why the video isn't playing,
// for a settings line (None: all fine or the wallpaper isn't a video)
pub fn problem() -> Option<&'static str> {
    let wall = crate::theme::Theme::read().wallpaper.clone();
    if !is_video(&wall) || !enabled() {
        return None;
    }
    if !have_player() {
        return Some("не найден mpvpaper — вместо видео неподвижный кадр. Поставь пакет mpvpaper и перезапусти шелл");
    }
    if FAILS.lock().ok().is_some_and(|f| f.values().any(|n| *n >= MAX_FAILS)) {
        return Some("mpvpaper падает на этом файле — показываю неподвижный кадр");
    }
    None
}

fn sock_for(monitor: &str) -> PathBuf {
    let run = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| String::from("/tmp"));
    let safe: String = monitor.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c } else { '_' }).collect();
    PathBuf::from(run).join("prismshell").join(format!("mpv-{safe}.sock"))
}

// ─── плееры / players ───

struct Player {
    child: Child,
    file: String,
    sock: PathBuf,
    // сокет ответил (поверхность шелла поднята) / the socket answered (the shell surface was raised)
    raised: bool,
    // кадры пошли (постер гаснет) / frames are running (the poster fades)
    ready: bool,
    paused: bool,
    started: Instant,
}

static PLAYERS: Mutex<Option<HashMap<String, Player>>> = Mutex::new(None);
static FAILS: LazyLock<Mutex<HashMap<String, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static SEEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);

// окно обоев отметилось: этот экран есть / the wallpaper window checked in: this screen exists
fn note_seen(monitor: &str) {
    let mut s = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let set = s.get_or_insert_with(HashSet::new);
    if !set.contains(monitor) {
        set.insert(monitor.to_string());
    }
}

// команда mpv через сокет; ответ — поле data / an mpv command over the socket; the reply is its data field
fn ipc(sock: &Path, cmd: Value) -> Option<Value> {
    let mut s = UnixStream::connect(sock).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(300))).ok()?;
    s.set_write_timeout(Some(Duration::from_millis(300))).ok()?;
    writeln!(s, "{}", json!({ "command": cmd, "request_id": 7 })).ok()?;
    let mut r = BufReader::new(s);
    // в сокет сыплются и события — ищем свой ответ / events pour into the socket too: look for our reply
    for _ in 0..32 {
        let mut line = String::new();
        if r.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let Ok(v) = serde_json::from_str::<Value>(&line) else { continue };
        if v.get("request_id").and_then(Value::as_i64) == Some(7) {
            return (v["error"] == "success").then(|| v.get("data").cloned().unwrap_or(Value::Null));
        }
    }
    None
}

fn spawn(monitor: &str, file: &str, paused: bool) -> Option<Player> {
    let sock = sock_for(monitor);
    if let Some(d) = sock.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::remove_file(&sock);
    let opts = format!(
        "no-audio loop-file=inf panscan=1.0 hwdec=auto-safe keep-open=yes pause={} input-ipc-server={}",
        if paused { "yes" } else { "no" },
        sock.display()
    );
    let mut cmd = Command::new("mpvpaper");
    cmd.args(["-o", &opts, monitor, file]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    // плеер не переживает шелл / the player doesn't outlive the shell
    unsafe {
        use std::os::unix::process::CommandExt;
        cmd.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
            Ok(())
        });
    }
    let child = cmd.spawn().ok()?;
    Some(Player { child, file: file.to_string(), sock, raised: false, ready: false, paused, started: Instant::now() })
}

fn stop(mut p: Player) {
    let _ = p.child.kill();
    let _ = p.child.wait();
    let _ = std::fs::remove_file(&p.sock);
}

// ставить ли на паузу видео на этом экране / whether to pause the video on this screen
fn want_pause(monitor: &str, mode: &str) -> bool {
    if crate::lock::locked() {
        return true;
    }
    let m = crate::mango::Mango::read();
    let here = m.clients.iter().filter(|c| c.monitor == monitor && c.visible && !c.minimized);
    match mode {
        "never" => false,
        "fullscreen" => here.clone().any(|c| c.fullscreen),
        _ => here.clone().count() > 0,
    }
}

// ─── состояние для окна обоев / state for the wallpaper window ───

struct Mon {
    // 1 — постер виден, 0 — видео / 1: the poster shows, 0: the video
    k: Animation,
    token: u32,
}

pub struct Live {
    mons: HashMap<String, Mon>,
}

fn poster_anim(v: f32) -> Animation {
    Animation::new(v).duration(Duration::from_millis(700)).easing(Easing::Out)
}

impl Service for Live {
    fn new() -> Self {
        // плееры прошлого запуска (шелл упал раньше, чем успел их погасить) / players from a previous run (the shell fell
        // before it could stop them)
        let _ = crate::sys::run(&["pkill", "-f", "input-ipc-server=.*prismshell/mpv-"]);
        Live { mons: HashMap::new() }
    }

    fn interval() -> Duration {
        TICK
    }

    fn listen() {
        loop {
            std::thread::sleep(TICK);
            tick();
        }
    }
}

fn set_k(monitor: &str, poster: bool, raise: bool) {
    let mut l = Live::write();
    let m = l.mons.entry(monitor.to_string()).or_insert_with(|| Mon { k: poster_anim(1.0), token: 0 });
    let changed_k = (m.k.target() - if poster { 1.0 } else { 0.0 }).abs() > 0.01;
    if changed_k {
        m.k.to(if poster { 1.0 } else { 0.0 });
    }
    if raise {
        m.token = m.token.wrapping_add(1).max(1);
    }
    if !changed_k && !raise {
        l.quiet();
    }
}

fn tick() {
    let wall = crate::theme::Theme::read().wallpaper.clone();
    let want = (enabled() && is_video(&wall) && have_player() && Path::new(&wall).exists()).then(|| wall.clone());
    // постера нет (обои поставили не через шелл, кэш почистили) — сделать, иначе до первого кадра пусто / no poster (the
    // wallpaper was set outside the shell, the cache was cleared): make one, otherwise it's empty until the first frame
    if is_video(&wall) && crate::wallpaper::still(&wall).is_empty() {
        static TRIED: Mutex<Option<String>> = Mutex::new(None);
        let fresh = {
            let mut t = TRIED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let fresh = t.as_deref() != Some(wall.as_str());
            *t = Some(wall.clone());
            fresh
        };
        if fresh && !crate::palette::still(&wall).is_empty() {
            // окно обоев перерисуется с постером / the wallpaper window redraws with the poster
            drop(Live::write());
        }
    }
    let mode = crate::theme::setting_str("liveWallPause", "windows");
    let seen: Vec<String> = SEEN.lock().ok().and_then(|s| s.as_ref().map(|s| s.iter().cloned().collect())).unwrap_or_default();
    // сменились обои — счётчик падений с нуля / the wallpaper changed: the failure count starts over
    static LAST_WANT: Mutex<Option<String>> = Mutex::new(None);
    {
        let mut lw = LAST_WANT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *lw != want {
            *lw = want.clone();
            FAILS.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        }
    }
    let mut guard = PLAYERS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let players = guard.get_or_insert_with(HashMap::new);
    // экраны, которых больше нет, — плееры долой / screens that are gone: their players go
    let gone: Vec<String> = players.keys().filter(|k| !seen.contains(k)).cloned().collect();
    for k in gone {
        if let Some(p) = players.remove(&k) {
            stop(p);
        }
    }
    for mon in &seen {
        // не то видео (или видео не нужно) — остановить / the wrong video (or no video wanted): stop
        if players.get(mon).is_some_and(|p| Some(&p.file) != want.as_ref()) {
            if let Some(p) = players.remove(mon) {
                stop(p);
            }
            set_k(mon, true, false);
        }
        // упал — постер, счётчик / it died: the poster, the count
        if let Some(p) = players.get_mut(mon) {
            if matches!(p.child.try_wait(), Ok(Some(_))) {
                let quick = p.started.elapsed() < Duration::from_secs(20);
                if let Some(p) = players.remove(mon) {
                    stop(p);
                }
                let mut f = FAILS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
                let n = f.entry(mon.clone()).or_insert(0);
                *n = if quick { *n + 1 } else { 1 };
                drop(f);
                set_k(mon, true, false);
            }
        }
        let Some(file) = want.as_ref() else { continue };
        let paused = want_pause(mon, &mode);
        if !players.contains_key(mon) {
            let fails = FAILS.lock().ok().and_then(|f| f.get(mon).copied()).unwrap_or(0);
            if fails >= MAX_FAILS {
                continue;
            }
            if let Some(p) = spawn(mon, file, paused) {
                players.insert(mon.clone(), p);
            }
            continue;
        }
        let Some(p) = players.get_mut(mon) else { continue };
        // сокет ответил — плеер на экране: поднять обои шелла над ним (пока с постером) / the socket answered, the player is on
        // screen: raise the shell's wallpaper above it (still with the poster)
        if !p.raised {
            if ipc(&p.sock, json!(["get_property", "pid"])).is_some() {
                p.raised = true;
                set_k(mon, true, true);
            }
            continue;
        }
        if p.paused != paused && ipc(&p.sock, json!(["set_property", "pause", paused])).is_some() {
            p.paused = paused;
        }
        // кадры идут — постер гаснет; на паузе до первого кадра постер и так почти тот же кадр / frames are running: the poster
        // fades; paused before the first frame, the poster is nearly the same frame anyway
        if !p.ready {
            let t = ipc(&p.sock, json!(["get_property", "playback-time"])).and_then(|v| v.as_f64()).unwrap_or(0.0);
            if t > 0.05 {
                p.ready = true;
                set_k(mon, false, false);
            }
        }
    }
    // видео не нужно вовсе — постер везде / no video wanted at all: the poster everywhere
    if want.is_none() {
        for mon in &seen {
            set_k(mon, true, false);
        }
    }
}

// для окна обоев: насколько виден постер (1 — весь) и метка поверхности / for the wallpaper window: how visible the poster is
// (1: fully) and the surface token
pub fn for_window(monitor: &str) -> (f32, u32) {
    note_seen(monitor);
    let l = Live::read();
    match l.mons.get(monitor) {
        Some(m) => (m.k.value().clamp(0.0, 1.0), m.token),
        None => (1.0, 0),
    }
}

// ─── живое превью в выборе обоев / a live preview in the wallpaper picker ───
// Видео в выборе обоев показывается движением, чтобы сразу было видно, что обои живые, и плавно, а не трясущейся картинкой
// (неко, 14.11). Само видео туда не потянуть, поэтому ffmpeg один раз раскладывает его начало в кадры: не дольше 5 секунд,
// 30 кадров в секунду, 320 px по ширине, JPEG среднего качества (не гифка: у той 256 цветов и полосы на градиентах) — в
// ~/.cache/prismshell/wall-previews/<md5>/. Крутит их та же «тикалка», что и гифки (gifanim::sequence). Пока кадры делаются —
// постер
// Video in the wallpaper picker is shown moving, so it's clear at once the wallpaper is live, and smoothly, not as a shaking
// picture (neko, 14 Nov). The video itself can't go there, so ffmpeg once lays its beginning out as frames: no longer than 5
// seconds, 30 frames per second, 320 px wide, medium-quality JPEG (not a GIF: that has 256 colours and banding on gradients)
// into ~/.cache/prismshell/wall-previews/<md5>/. The same ticker that plays GIFs plays them (gifanim::sequence). While the frames
// are being made, the poster shows

// постер для живых обоев, которые ещё ни разу не ставили: без него плитка в выборе обоев пустая / a poster for a live
// wallpaper that was never set yet: without it its tile in the picker is empty
pub fn ensure_poster(path: &str) {
    static ASKED: Mutex<Option<HashSet<String>>> = Mutex::new(None);
    {
        let mut a = ASKED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !a.get_or_insert_with(HashSet::new).insert(path.to_string()) {
            return;
        }
    }
    let p = path.to_string();
    crate::sys::bg(move || {
        if !crate::palette::still(&p).is_empty() {
            amane::Lock::refresh();
        }
    });
}

// два режима превью (настройка «Превью живых обоев»): лёгкий (по умолчанию) — движется только выбранная плитка, 5 секунд,
// 320 px; полный — движутся все плитки на виду, всё видео (до минуты), 480 px и лучше качество. Кадры не держатся в памяти:
// показанный освобождается, следующий читается с диска заранее, поэтому память почти не растёт, а платой в полном режиме
// идёт процессор — около 30 разборов JPEG в секунду на каждую видимую плитку, и только пока выбор обоев открыт. Минута —
// потолок ради диска (~35 МБ кадров на видео при 480 px); петля длиннее на глаз не отличается
// two preview modes (the "Live wallpaper preview" setting): light (the default) moves only the chosen tile, 5 seconds, 320 px;
// full moves every tile in view, the whole video (up to a minute), 480 px and better quality. Frames aren't kept in memory:
// a shown one is freed and the next is read from disk ahead of time, so memory barely grows, and in full mode the price is the
// CPU: about 30 JPEG decodes a second per visible tile, and only while the picker is open. A minute is a ceiling for the disk's
// sake (~35 MB of frames per video at 480 px); a longer loop looks no different

struct PreviewMode {
    tag: &'static str,
    secs: u32,
    width: u32,
    quality: u32,
}

const LIGHT: PreviewMode = PreviewMode { tag: "light", secs: 5, width: 320, quality: 6 };
const FULL: PreviewMode = PreviewMode { tag: "full", secs: 60, width: 480, quality: 4 };

// полный режим превью в выборе обоев / the full preview mode in the picker
pub fn full_preview() -> bool {
    crate::theme::setting_str("wallPreview", "light") == "full"
}

fn mode() -> &'static PreviewMode {
    if full_preview() { &FULL } else { &LIGHT }
}

static MAKING: Mutex<Option<HashSet<String>>> = Mutex::new(None);
// ffmpeg по одному: в полном режиме выбор обоев просит превью сразу у всех видео, а параллельные ffmpeg положили бы i3
// ffmpeg one at a time: in full mode the picker asks every video for a preview at once, and parallel ffmpegs would choke an i3
static QUEUE: Mutex<()> = Mutex::new(());

fn preview_dir(video: &str, m: &PreviewMode) -> PathBuf {
    use md5::{Digest, Md5};
    // имя — от пути, времени изменения и режима: заменили файл — превью новое / named by the path, mtime and mode: a replaced
    // file gets a new preview
    let mtime = std::fs::metadata(video).and_then(|m| m.modified()).ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    let hex: String = Md5::digest(format!("{video}|{mtime}|{}", m.tag).as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".cache/prismshell/wall-previews").join(hex)
}

// папка готовых кадров превью; нет — поставить в очередь на изготовление и вернуть None / the folder of ready preview frames;
// none: queue it for making and return None
pub fn preview(video: &str) -> Option<String> {
    let m = mode();
    let dir = preview_dir(video, m);
    // метка «готово» ставится последней: недоделанная папка не считается / the "done" mark goes last: a half-made folder
    // doesn't count
    if dir.join("done").exists() {
        return Some(dir.to_string_lossy().into_owned());
    }
    {
        let mut mk = MAKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let set = mk.get_or_insert_with(HashSet::new);
        if !set.insert(format!("{video}|{}", m.tag)) {
            return None;
        }
    }
    let (v, d) = (video.to_string(), dir.to_string_lossy().into_owned());
    let vf = format!("fps=30,scale={}:-2:flags=bilinear", m.width);
    let (secs, q) = (m.secs.to_string(), m.quality.to_string());
    crate::sys::bg(move || {
        let _turn = QUEUE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        crate::sys::sh(r#"rm -rf "$2"; mkdir -p "$2" || exit 1
            nice -n 10 ffmpeg -loglevel error -y -t "$4" -i "$1" -an -vf "$3" -q:v "$5" "$2/%04d.jpg" </dev/null
            [ -s "$2/0001.jpg" ] && : > "$2/done" || rm -rf "$2""#, &[&v, &d, &vf, &secs, &q]);
        // готово — выбор обоев перерисуется с движением / done: the picker redraws with motion
        amane::Lock::refresh();
    });
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn video_by_extension() {
        assert!(is_video("/a/b/clip.MP4"));
        assert!(is_video("x.webm"));
        assert!(!is_video("x.gif"));
        assert!(!is_video("x.png"));
    }

    #[test]
    fn socket_name_is_safe() {
        let s = sock_for("HDMI-A-1");
        assert!(s.to_string_lossy().ends_with("prismshell/mpv-HDMI-A-1.sock"));
        let s = sock_for("weird name/1");
        assert!(s.file_name().unwrap().to_string_lossy() == "mpv-weird_name_1.sock");
    }
}
