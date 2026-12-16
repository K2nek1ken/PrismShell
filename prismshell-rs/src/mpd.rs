// MPD — фоновый музыкальный проигрыватель без окна (как Mpd.qml в старом шелле). Управление и очередь — через mpc,
// изменения ловим через «mpc idleloop», так что опроса нет (кроме прогресса, пока играет). Обложка — встроенная в файл
// (ffmpeg достаёт её один раз в кэш) или картинка рядом с треком. Плейлисты — обычные .m3u в папке MPD, их видит любой плеер.
// Скрипты (плавное переключение, перемешивание-режим) лежат в бинарнике и кладутся в ~/.local/share/prismshell/scripts —
// новый шелл не зависит от файлов старого.
// MPD: a background music player with no window (like Mpd.qml in the old shell). Controls and the queue go through mpc,
// changes are caught via "mpc idleloop", so there's no polling (except progress while playing). The cover is the one embedded in
// the file (ffmpeg extracts it once into a cache) or a picture next to the track. Playlists are plain .m3u files in MPD's folder,
// any player sees them. The scripts (smooth skipping, shuffle as a mode) live in the binary and are put into
// ~/.local/share/prismshell/scripts, so the new shell doesn't depend on the old one's files.

use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use amane::Service;
use md5::{Digest, Md5};

use crate::sys::{self, bg};


#[derive(Clone, Debug, Default, PartialEq)]
pub struct Track {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub time: String,
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub dir: bool,
    pub name: String,
    pub file: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Playlist {
    pub name: String,
    pub count: usize,
    pub cover: String,
    pub desc: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Repeat {
    #[default]
    Off,
    All,
    One,
}

#[derive(Default)]
pub struct Mpd {
    pub alive: bool,
    pub playing: bool,
    pub paused: bool,
    pub pos: Option<usize>,
    pub elapsed: f32,
    pub duration: f32,
    pub repeat: Repeat,
    pub cur: Track,
    pub queue: Vec<Track>,
    pub art: String,
    // библиотека: открытая папка и что в ней; поиск / the library: the open folder and its contents; search
    pub path: String,
    pub entries: Vec<Entry>,
    pub found: Vec<Track>,
    // плейлисты и открытый / playlists and the open one
    pub playlists: Vec<Playlist>,
    pub open_list: String,
    pub list_tracks: Vec<String>,
    // убранный трек можно вернуть несколько секунд / a removed track can be brought back for a few seconds
    pub undo: Option<(Track, usize, Instant)>,
    // куда переключили руками (обложка уезжает в ту сторону) / which way it was skipped by hand (the cover slides that way)
    pub skip_dir: i8,
    pub skip_at: Option<Instant>,
    tick_at: Option<Instant>,
}

impl Service for Mpd {
    fn new() -> Self {
        if crate::audiofx::demo() {
            return demo_state();
        }
        Mpd::default()
    }

    fn listen() {
        if crate::audiofx::demo() {
            return;
        }
        // события mpd: любое изменение — перечитать; mpd упал — пробуем снова / mpd events: any change means reread; mpd died: retry
        std::thread::spawn(|| loop {
            refresh();
            if let Ok(mut child) = Command::new("mpc").args(["idleloop", "player", "playlist", "options", "stored_playlist", "database"])
                .stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
            {
                if let Some(out) = child.stdout.take() {
                    for line in BufReader::new(out).lines() {
                        let Ok(l) = line else { break };
                        refresh();
                        if l.contains("stored_playlist") {
                            load_lists();
                        }
                    }
                }
                let _ = child.wait();
            }
            std::thread::sleep(Duration::from_secs(3));
        });
        // прогресс тикает сам, пока играет; снятие отмены по времени / progress ticks by itself while playing; the undo expires
        let mut turn = 0u32;
        let mut real: Option<(f32, String)> = None;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            turn = turn.wrapping_add(1);
            // prismshell: раз в 5 секунд — сверка с настоящим временем mpd. Бывает, что вывод звука встаёт (неко, 19.11: на
            // уведомлении о батарее музыка замолкла, а полоска шла дальше; так же было в старом шелле): mpd всё ещё «играет»,
            // но время у него стоит. Тогда полоска встаёт вместе с ним, а mpd получает пинок — пауза и снова игра, вывод
            // открывается заново (выключатель mpdUnstall)
            // once every 5 seconds, a check against mpd's real time. Sometimes the sound output stalls (neko, 19 Nov: music went
            // silent on the battery notification while the bar kept going; the old shell had the same): mpd still "plays" but
            // its time stands still. Then the bar stops with it, and mpd gets a kick, pause and play again, which reopens the
            // output (the mpdUnstall switch)
            if turn % 10 == 0 && Mpd::read().playing {
                // «[playing] #3/10   1:23/3:45 (35%)»
                let st = sys::run(&["mpc"]);
                let line = st.out.lines().find(|l| l.starts_with("[playing]") || l.starts_with("[paused]")).unwrap_or("").to_string();
                let mut parts = line.split_whitespace().skip(1);
                let key = parts.next().unwrap_or("").to_string();
                let now_t = parts.next().and_then(|v| v.split('/').next())
                    .map(|v| v.split(':').fold(0.0f32, |a, p| a * 60.0 + p.parse::<f32>().unwrap_or(0.0)));
                if line.starts_with("[playing]") && let Some(t) = now_t {
                    if let Some((before, k)) = &real && *k == key && (t - before).abs() < 0.5 {
                        {
                            let mut m = Mpd::write();
                            m.elapsed = t;
                            m.tick_at = Some(Instant::now());
                        }
                        if crate::theme::setting_bool("mpdUnstall", true) {
                            eprintln!("prismshell: mpd says it plays but its time stands at {t:.0}s, kicking the output");
                            sys::run(&["mpc", "-q", "pause"]);
                            std::thread::sleep(Duration::from_millis(300));
                            sys::run(&["mpc", "-q", "play"]);
                        }
                        real = None;
                        continue;
                    }
                    real = Some((t, key));
                } else {
                    real = None;
                }
            }
            let mut m = Mpd::write();
            let mut changed = false;
            if m.playing {
                let now = Instant::now();
                let dt = m.tick_at.map(|t| now.duration_since(t).as_secs_f32()).unwrap_or(0.0);
                m.tick_at = Some(now);
                m.elapsed = (m.elapsed + dt).min(m.duration.max(0.0));
                changed = true;
            }
            if m.undo.as_ref().is_some_and(|u| u.2.elapsed() > Duration::from_secs(6)) {
                m.undo = None;
                changed = true;
            }
            if !changed {
                m.quiet();
            }
        }
    }
}

// для снимков (PRISM_DEMO_MUSIC): выдуманная очередь, играет третий трек / for screenshots (PRISM_DEMO_MUSIC): a made-up queue,
// the third track playing
fn demo_state() -> Mpd {
    let tr = |title: &str, artist: &str, time: &str| Track { title: title.into(), artist: artist.into(), album: "Demo".into(), time: time.into(),
        file: format!("Demo/{title}.flac") };
    let queue = vec![tr("Морская", "Мираж", "3:41"), tr("Night Drive", "Neon", "4:05"), tr("Lain", "Wired", "5:12"), tr("Чай", "Улун", "3:02"),
        tr("osu!", "Circles", "2:47"), tr("SANABI", "Grapple", "4:20")];
    Mpd { alive: true, playing: true, pos: Some(2), elapsed: 74.0, duration: 312.0, cur: queue[2].clone(), queue, ..Mpd::default() }
}

// ─── пути / paths ───

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

fn conf_value(key: &str) -> Option<String> {
    let text = std::fs::read_to_string(format!("{}/.config/mpd/mpd.conf", home())).ok()?;
    for l in text.lines() {
        let l = l.trim();
        if let Some(rest) = l.strip_prefix(key) {
            let v = rest.trim().trim_matches('"').to_string();
            return Some(v.replacen('~', &home(), 1).replace("$HOME", &home()));
        }
    }
    None
}

pub fn music_dir() -> PathBuf {
    if let Some(m) = conf_value("music_directory") {
        return PathBuf::from(m);
    }
    let x = sys::run(&["xdg-user-dir", "MUSIC"]).out.trim().to_string();
    if !x.is_empty() { PathBuf::from(x) } else { PathBuf::from(format!("{}/Music", home())) }
}

pub fn playlist_dir() -> PathBuf {
    conf_value("playlist_directory").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(format!("{}/.local/share/mpd/playlists", home())))
}

use crate::sys::script;

// ─── чтение состояния / reading the state ───

// картинки обложки рядом с треком, по порядку / cover pictures next to the track, in order
const SIDE_COVERS: [&str; 7] = ["cover.jpg", "cover.png", "folder.jpg", "folder.png", "Cover.jpg", "Folder.jpg", "front.jpg"];

fn cover_for(file: &str) -> String {
    if file.is_empty() {
        return String::new();
    }
    let full = music_dir().join(file);
    if !full.is_file() {
        return String::new();
    }
    let cache = PathBuf::from(format!("{}/.cache/prismshell/covers", home()));
    let _ = std::fs::create_dir_all(&cache);
    let hex: String = Md5::digest(file.as_bytes()).iter().map(|b| format!("{b:02x}")).collect();
    let ok = |p: &Path| std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false);
    let modified = |p: &Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    // копия годится, только если она не старше того, из чего сделана: заменил обложку — копия делается заново, убрал — пропадает
    // (раньше старая оставалась навсегда). Поэтому у встроенной обложки и у картинки рядом — разные копии: копия картинки
    // жива, только пока сама картинка на месте. Старые копии без пометки — в мусор.
    // the copy is good only if it isn't older than what it was made from: replace the cover and the copy is made again, remove
    // it and the copy goes (the old one used to stay forever). So the embedded cover and the picture next to the track get
    // different copies: the picture's copy lives only while the picture is there. Old unmarked copies go in the bin.
    let fresh = |copy: &Path, sources: &[&Path]| ok(copy) && match (modified(copy), sources.iter().filter_map(|p| modified(p)).max()) {
        (Some(c), Some(s)) => c >= s,
        _ => true,
    };
    let _ = std::fs::remove_file(cache.join(format!("{}.jpg", &hex[..20])));
    let (embedded, beside) = (cache.join(format!("{}-e.jpg", &hex[..20])), cache.join(format!("{}-s.jpg", &hex[..20])));
    let side = full.parent().and_then(|dir| SIDE_COVERS.iter().map(|x| dir.join(x)).find(|p| p.is_file()));
    if fresh(&embedded, &[&full]) {
        return embedded.to_string_lossy().into_owned();
    }
    if let Some(side) = &side
        && fresh(&beside, &[&full, side]) {
        return beside.to_string_lossy().into_owned();
    }
    let _ = std::fs::remove_file(&beside);
    // встроенная обложка — один раз через ffmpeg / the embedded cover, once via ffmpeg
    let _ = Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(&full)
        .args(["-an", "-frames:v", "1", "-vf", "scale=512:512:force_original_aspect_ratio=decrease"]).arg(&embedded)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if ok(&embedded) {
        return embedded.to_string_lossy().into_owned();
    }
    let _ = std::fs::remove_file(&embedded);
    // картинка рядом с треком — тоже уменьшенной копией: сканы обложек бывают по 3000 px, а в памяти держать их целиком незачем
    // a picture next to the track, as a shrunk copy too: cover scans can be 3000 px, and there's no point keeping them whole
    let Some(side) = side else {
        return String::new();
    };
    let _ = Command::new("ffmpeg").args(["-v", "quiet", "-y", "-i"]).arg(&side)
        .args(["-vf", "scale=512:512:force_original_aspect_ratio=decrease"]).arg(&beside)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    if ok(&beside) {
        return beside.to_string_lossy().into_owned();
    }
    let _ = std::fs::remove_file(&beside);
    side.to_string_lossy().into_owned()
}

fn name_of(file: &str) -> String {
    file.rsplit('/').next().unwrap_or(file).to_string()
}

pub fn refresh() {
    let st = sys::run(&["mpc", "-f", "%title%\t%artist%\t%album%\t%file%", "status"]);
    let alive = st.ok && !st.out.is_empty();
    let lines: Vec<&str> = st.out.lines().collect();
    let opt = lines.iter().find(|l| l.contains("repeat:")).copied().unwrap_or("");
    let rep = opt.contains("repeat: on");
    let single = opt.contains("single: on");
    let repeat = if !rep { Repeat::Off } else if single { Repeat::One } else { Repeat::All };
    let state_line = lines.iter().find(|l| l.starts_with("[playing]") || l.starts_with("[paused]")).copied();
    let (mut playing, mut paused, mut pos, mut elapsed, mut duration, mut cur) = (false, false, None, 0.0, 0.0, Track::default());
    if let Some(s) = state_line {
        playing = s.starts_with("[playing]");
        paused = !playing;
        // [playing] #3/10   1:23/3:45 (35%)
        let mut parts = s.split_whitespace().skip(1);
        if let Some(p) = parts.next().and_then(|x| x.strip_prefix('#')) {
            pos = p.split('/').next().and_then(|n| n.parse::<usize>().ok()).map(|n| n.saturating_sub(1));
        }
        if let Some(t) = parts.next() {
            let mut tt = t.split('/');
            let sec = |x: Option<&str>| -> f32 {
                x.map(|v| v.split(':').fold(0.0, |a, p| a * 60.0 + p.parse::<f32>().unwrap_or(0.0))).unwrap_or(0.0)
            };
            elapsed = sec(tt.next());
            duration = sec(tt.next());
        }
        let f: Vec<&str> = lines.first().copied().unwrap_or("").split('\t').collect();
        let file = f.get(3).copied().unwrap_or("").to_string();
        cur = Track {
            title: f.first().filter(|x| !x.is_empty()).map(|x| x.to_string()).unwrap_or_else(|| name_of(&file)),
            artist: f.get(1).copied().unwrap_or("").to_string(),
            album: f.get(2).copied().unwrap_or("").to_string(),
            time: String::new(),
            file,
        };
    }
    let ql = sys::run(&["mpc", "playlist", "-f", "%title%\t%artist%\t%time%\t%file%"]).out;
    let queue: Vec<Track> = ql.lines().filter(|l| !l.is_empty()).map(|l| {
        let f: Vec<&str> = l.split('\t').collect();
        let file = f.get(3).copied().unwrap_or("").to_string();
        Track {
            title: f.first().filter(|x| !x.is_empty()).map(|x| x.to_string()).unwrap_or_else(|| name_of(&file)),
            artist: f.get(1).copied().unwrap_or("").to_string(),
            album: String::new(),
            time: f.get(2).copied().unwrap_or("").to_string(),
            file,
        }
    }).collect();
    let same_file = Mpd::read().cur.file == cur.file;
    let art = if same_file { Mpd::read().art.clone() } else { cover_for(&cur.file) };
    let mut m = Mpd::write();
    let changed = m.alive != alive || m.playing != playing || m.paused != paused || m.pos != pos || m.repeat != repeat
        || m.cur != cur || m.queue != queue || m.art != art || (m.elapsed - elapsed).abs() > 1.5 || m.duration != duration;
    m.alive = alive;
    m.playing = playing;
    m.paused = paused;
    m.pos = pos;
    m.elapsed = elapsed;
    m.tick_at = Some(Instant::now());
    m.duration = duration;
    m.repeat = repeat;
    m.cur = cur;
    m.queue = queue;
    m.art = art;
    if !changed {
        m.quiet();
    }
}

// ─── управление / controls ───

fn mpc(args: &[&str]) {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    bg(move || {
        let mut a = vec!["-q"];
        a.extend(args.iter().map(String::as_str));
        let _ = Command::new("mpc").args(&a).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

fn sh(script: &'static str, args: Vec<String>) {
    bg(move || {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        sys::sh(script, &refs);
    });
}

// настройка поменялась — применить к MPD сразу (раньше плавный переход из настроек доходил до MPD только после перезапуска
// шелла) / a setting changed: apply it to MPD at once (the crossfade from the settings used to reach MPD only after a shell restart)
pub fn on_setting(key: &str) {
    if key == "crossfade" {
        sys::spawn(&["mpc", "-q", "crossfade", &crossfade().to_string()]);
    }
}

pub fn crossfade() -> u32 {
    crate::theme::setting_num("crossfade", 3.0).clamp(0.0, 15.0) as u32
}

// ручное переключение — с плавным переходом громкости, если кроссфейд включён / manual skipping with a smooth volume transition if crossfade is on
fn skip(args: &[&str]) {
    if crossfade() > 0 {
        let mut a = vec![script("mpd-skip.sh")];
        a.extend(args.iter().map(|s| s.to_string()));
        bg(move || {
            let refs: Vec<&str> = a.iter().map(String::as_str).collect();
            let mut full = vec!["sh"];
            full.extend(refs);
            sys::run(&full);
        });
    } else {
        mpc(args);
    }
}

pub fn toggle() {
    if Mpd::read().queue.is_empty() {
        play_all();
    } else {
        mpc(&["toggle"]);
    }
}
pub fn next() {
    {
        let mut m = Mpd::write();
        m.skip_dir = 1;
        m.skip_at = Some(Instant::now());
    }
    skip(&["next"]);
}
pub fn prev() {
    {
        let mut m = Mpd::write();
        m.skip_dir = -1;
        m.skip_at = Some(Instant::now());
    }
    skip(&["prev"]);
}
pub fn play(i: usize) {
    skip(&["play", &(i + 1).to_string()]);
}
pub fn seek_frac(f: f32) {
    let f = f.clamp(0.0, 1.0);
    {
        let mut m = Mpd::write();
        m.elapsed = m.duration * f;
    }
    mpc(&["seek", &format!("{}%", (f * 100.0).round() as i32)]);
}
pub fn seek_rel(sec: i32) {
    if sec == 0 {
        return;
    }
    {
        let mut m = Mpd::write();
        m.elapsed = (m.elapsed + sec as f32).clamp(0.0, m.duration);
    }
    mpc(&["seek", &format!("{}{}", if sec > 0 { "+" } else { "-" }, sec.abs())]);
}

// перемешивание — режим (скрипт): включил — очередь переставляется по-настоящему, выключил — прежний порядок
// shuffle is a mode (the script): on reorders the queue for real, off restores the old order
pub fn shuffle_on() -> bool {
    crate::theme::setting_bool("mpdShuffle", false)
}
pub fn toggle_shuffle() {
    let on = !shuffle_on();
    crate::theme::set_setting("mpdShuffle", serde_json::json!(on));
    let s = script("mpd-shuffle.sh");
    bg(move || {
        sys::run(&["sh", &s, if on { "on" } else { "off" }]);
    });
}
// повтор по кругу: выкл → весь список → один трек → выкл / repeat cycles: off → the whole list → one track → off
pub fn cycle_repeat() {
    match Mpd::read().repeat {
        Repeat::Off => mpc(&["repeat", "on"]),
        Repeat::All => mpc(&["single", "on"]),
        Repeat::One => {
            mpc(&["repeat", "off"]);
            mpc(&["single", "off"]);
        }
    }
}

pub fn remove(i: usize) {
    let t = Mpd::read().queue.get(i).cloned();
    if let Some(t) = t {
        Mpd::write().undo = Some((t, i, Instant::now()));
        mpc(&["del", &(i + 1).to_string()]);
    }
}
pub fn undo_remove() {
    let u = Mpd::write().undo.take();
    if let Some((t, i, _)) = u {
        sh(r#"mpc -q add "$1" && n=$(mpc playlist | wc -l) && mpc -q move "$n" "$2""#, vec![t.file, (i + 1).to_string()]);
    }
}
// «воспроизвести далее» — сразу после текущего / "play next": right after the current one
pub fn play_next(i: usize) {
    let pos = Mpd::read().pos;
    let to = match pos {
        None => 0,
        Some(p) if i > p => p + 1,
        Some(p) => p,
    };
    if to != i {
        mpc(&["move", &(i + 1).to_string(), &(to + 1).to_string()]);
    }
}
pub fn add(file: &str, next: bool) {
    if next && Mpd::read().pos.is_some() {
        mpc(&["insert", file]);
    } else {
        mpc(&["add", file]);
    }
}
pub fn add_dir(p: &str, next: bool) {
    if next && Mpd::read().pos.is_some() {
        sh(r#"mpc -f "%file%" listall "$1" | tac | while read -r f; do mpc -q insert "$f"; done"#, vec![p.to_string()]);
    } else {
        mpc(&["add", p]);
    }
}
// играть трек вместе с его папкой / play a track along with its folder
pub fn play_in_folder(file: &str) {
    let dir = match file.rfind('/') { Some(i) => file[..i].to_string(), None => String::from("/") };
    sh(r#"mpc -q clear && mpc -q add "$1" && i=$(mpc -f "%file%" playlist | grep -nxF "$2" | cut -d: -f1 | head -1) && mpc -q play "${i:-1}"; sh "$3" ifon"#,
        vec![dir, file.to_string(), script("mpd-shuffle.sh")]);
}
pub fn play_dir(p: &str) {
    sh(r#"mpc -q clear && mpc -q add "$1" && mpc -q play; sh "$2" ifon"#, vec![p.to_string(), script("mpd-shuffle.sh")]);
}
// только этот трек — в конец очереди и играть / only this track: to the end of the queue and play
pub fn play_now(file: &str) {
    sh(r#"mpc -q add "$1" && mpc -q play "$(mpc playlist | wc -l)""#, vec![file.to_string()]);
}
// вся библиотека / the whole library
pub fn play_all() {
    sh(r#"mpc -q update --wait; mpc -q clear; mpc -q add /; mpc -q play; sh "$1" ifon"#, vec![script("mpd-shuffle.sh")]);
}
pub fn update_db() {
    mpc(&["update"]);
}
pub fn clear_queue() {
    mpc(&["clear"]);
}

// показать трек в файловом менеджере (выделенным), иначе открыть его папку / show the track in the file manager (selected), else open its folder
pub fn reveal(file: &str) {
    let full = music_dir().join(file);
    bg(move || {
        let uri = format!("file://{}", full.to_string_lossy().replace('%', "%25").replace(' ', "%20"));
        let ok = sys::run(&["gdbus", "call", "--session", "--dest", "org.freedesktop.FileManager1", "--object-path",
            "/org/freedesktop/FileManager1", "--method", "org.freedesktop.FileManager1.ShowItems", &format!("['{uri}']"), ""]).ok;
        if !ok {
            let dir = full.parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
            crate::fm::open_folder(&dir);
        }
    });
}

// MPD не запущен — запустить (служба пользователя, иначе сам) / MPD isn't running: start it (the user service, else directly)
pub fn start_mpd() {
    bg(|| {
        sys::sh("systemctl --user start mpd 2>/dev/null || mpd", &[]);
        std::thread::sleep(Duration::from_millis(800));
        refresh();
    });
}

// вышли из сеанса посреди трека (меню питания поставило паузу) — продолжаем / logged out mid-track (the power menu paused it): continue
pub fn resume_after_login() {
    let state = std::env::var("XDG_STATE_HOME").unwrap_or_else(|_| format!("{}/.local/state", home()));
    let f = format!("{state}/prismshell/mpd-resume");
    if !Path::new(&f).exists() {
        return;
    }
    let _ = std::fs::remove_file(&f);
    bg(|| {
        for _ in 0..10 {
            if sys::run(&["mpc", "-q", "play"]).ok {
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

// ─── библиотека / the library ───

const AUDIO: [&str; 16] = ["mp3", "flac", "ogg", "oga", "opus", "m4a", "aac", "wav", "wma", "alac", "ape", "mpc", "wv", "dsf", "aif", "aiff"];

pub fn browse(p: &str) {
    let p = p.to_string();
    Mpd::write().path = p.clone();
    bg(move || {
        let root = music_dir();
        let out = sys::run(&["mpc", "ls", if p.is_empty() { "/" } else { &p }]).out;
        let mut entries: Vec<Entry> = Vec::new();
        for e in out.lines().filter(|l| !l.is_empty()) {
            let on_disk = root.join(e);
            let ext = Path::new(e).extension().and_then(|x| x.to_str()).unwrap_or("").to_lowercase();
            let dir = if root.is_dir() { on_disk.is_dir() } else { !AUDIO.contains(&ext.as_str()) && !["m3u", "m3u8", "pls", "cue", "xspf"].contains(&ext.as_str()) };
            let audio = AUDIO.contains(&ext.as_str());
            if !dir && !audio {
                continue;
            }
            entries.push(Entry { dir, name: name_of(e), file: e.to_string() });
        }
        entries.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        entries.dedup();
        let mut m = Mpd::write();
        if m.path == p {
            m.entries = entries;
        }
    });
}

pub fn search(q: &str) {
    let q = q.trim().to_string();
    if q.is_empty() {
        Mpd::write().found.clear();
        return;
    }
    bg(move || {
        let out = sys::run(&["mpc", "search", "-f", "%title%\t%artist%\t%time%\t%file%", "any", &q]).out;
        let found: Vec<Track> = out.lines().filter(|l| !l.is_empty()).take(80).map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let file = f.get(3).copied().unwrap_or("").to_string();
            Track {
                title: f.first().filter(|x| !x.is_empty()).map(|x| x.to_string()).unwrap_or_else(|| name_of(&file)),
                artist: f.get(1).copied().unwrap_or("").to_string(),
                album: String::new(),
                time: f.get(2).copied().unwrap_or("").to_string(),
                file,
            }
        }).collect();
        Mpd::write().found = found;
    });
}

// ─── плейлисты / playlists ───

pub fn load_lists() {
    bg(|| {
        let dir = playlist_dir();
        let mut lists = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("m3u") {
                    continue;
                }
                let name = p.file_stem().and_then(|x| x.to_str()).unwrap_or("").to_string();
                let text = std::fs::read_to_string(&p).unwrap_or_default();
                let tracks: Vec<&str> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
                let desc = text.lines().find_map(|l| l.strip_prefix("#DESCRIPTION:")).unwrap_or("").replace("\\n", "\n");
                let mut cover = String::new();
                for ext in ["jpg", "png", "jpeg", "webp"] {
                    let c = dir.join(format!("{name}.{ext}"));
                    if c.is_file() {
                        cover = c.to_string_lossy().into_owned();
                        break;
                    }
                }
                if cover.is_empty() {
                    if let Some(first) = tracks.first() {
                        cover = cover_for(first);
                    }
                }
                lists.push(Playlist { name, count: tracks.len(), cover, desc });
            }
        }
        lists.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        let open = Mpd::read().open_list.clone();
        let tracks = if open.is_empty() { Vec::new() } else { list_tracks(&open) };
        let mut m = Mpd::write();
        m.playlists = lists;
        m.list_tracks = tracks;
    });
}

fn list_tracks(name: &str) -> Vec<String> {
    std::fs::read_to_string(playlist_dir().join(format!("{name}.m3u"))).unwrap_or_default()
        .lines().filter(|l| !l.is_empty() && !l.starts_with('#')).map(String::from).collect()
}

pub fn show_list(name: &str) {
    let tracks = if name.is_empty() { Vec::new() } else { list_tracks(name) };
    let mut m = Mpd::write();
    m.open_list = name.to_string();
    m.list_tracks = tracks;
}
pub fn play_list(name: &str) {
    sh(r#"mpc -q clear && mpc -q load "$1" && mpc -q play; sh "$2" ifon"#, vec![name.to_string(), script("mpd-shuffle.sh")]);
}
pub fn shuffle_list(name: &str) {
    crate::theme::set_setting("mpdShuffle", serde_json::json!(true));
    sh(r#"mpc -q clear && mpc -q load "$1" && mpc -q play && sh "$2" on"#, vec![name.to_string(), script("mpd-shuffle.sh")]);
}
pub fn append_list(name: &str) {
    mpc(&["load", name]);
}
pub fn delete_list(name: &str) {
    let dir = playlist_dir();
    for ext in ["m3u", "jpg", "jpeg", "png", "webp"] {
        let _ = std::fs::remove_file(dir.join(format!("{name}.{ext}")));
    }
    if Mpd::read().open_list == name {
        show_list("");
    }
    load_lists();
}
// трек — в конец плейлиста (нет такого — появится) / a track to the end of a playlist (created if missing)
pub fn add_to_list(name: &str, file: &str) {
    let dir = playlist_dir();
    let _ = std::fs::create_dir_all(&dir);
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join(format!("{name}.m3u"))) {
        let _ = writeln!(f, "{file}");
    }
    load_lists();
}
pub fn remove_from_list(name: &str, i: usize) {
    let p = playlist_dir().join(format!("{name}.m3u"));
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let mut k = 0;
    let out: Vec<&str> = text.lines().filter(|l| {
        if l.starts_with('#') || l.is_empty() {
            return true;
        }
        k += 1;
        k != i + 1
    }).collect();
    let _ = std::fs::write(&p, out.join("\n") + "\n");
    load_lists();
}
// очередь — в новый плейлист / the queue into a new playlist
pub fn save_queue_as(name: &str) {
    let name = name.trim().to_string();
    if name.is_empty() {
        return;
    }
    let files: Vec<String> = Mpd::read().queue.iter().map(|t| t.file.clone()).collect();
    let dir = playlist_dir();
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join(format!("{name}.m3u")), files.join("\n") + "\n");
    load_lists();
}

pub fn fmt_time(s: f32) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}
