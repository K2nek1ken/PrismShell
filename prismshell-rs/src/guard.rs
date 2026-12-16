// сторож шелла (неко: «у нас постоянно сам по себе в рандомный момент ломается шелл… курсор остаётся шелловским, но
// никакие кейбинды не работают»). Запущенный `prismshell` — это сторож: сам шелл он запускает своей копией-ребёнком и
// следит за ним.
//   • упал (panic, сигнал, убит из-за нехватки памяти) — сторож пишет, что случилось, в журнал падений и поднимает шелл
//     снова; после подъёма шелл сам говорит об этом тостом. Пять падений за две минуты — сдаётся, чтобы не крутиться;
//   • завис (не отвечает на ping 20 с, а до этого отвечал) — снимает, где стоят потоки (gdb, если есть, иначе то, что видно
//     в /proc), пишет в журнал и перезапускает;
//   • закрылся сам (код 0: выход из сеанса, `pkill`) — сторож уходит вместе с ним; перезапуск по просьбе — код 75.
// Журнал падений: ~/.local/state/prismshell/crash.log (сюда же — паники в фоновых потоках, с цепочкой вызовов).
// Плюс сочетания: mango запускает их без ~/.local/bin в PATH (старый `qs` лежал в /usr/bin, поэтому там всё работало),
// так что сочетания зовут шелл полным путём (bin()), а `prismshell ipc`, не найдя шелла, сам его запускает
//
// the shell's guard (neko: "the shell keeps breaking by itself at a random moment… the cursor stays the shell's, but no
// shortcuts work"). A started `prismshell` is the guard: it runs the shell itself as a child copy of itself and watches it.
//   • it crashed (a panic, a signal, killed for lack of memory): the guard writes what happened into the crash log and
//     brings the shell up again; once up, the shell says so in a toast. Five crashes in two minutes and it gives up so as not
//     to spin;
//   • it hung (no answer to a ping for 20 s after answering before): takes where the threads stand (gdb if it's there,
//     otherwise what /proc shows), writes it to the log and restarts;
//   • it closed by itself (code 0: logging out, `pkill`): the guard leaves with it; a restart on request is code 75.
// The crash log: ~/.local/state/prismshell/crash.log (panics in background threads go there too, with the call chain).
// Plus shortcuts: mango runs them without ~/.local/bin in PATH (the old `qs` lived in /usr/bin, which is why everything
// worked there), so shortcuts call the shell by its full path (bin()), and `prismshell ipc`, finding no shell, starts it itself

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::io::AsRawFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use amane::{IpcCall, ipc_socket};

// код «перезапусти меня» / the "restart me" exit code
pub const RESTART: i32 = 75;
// связь с композитором оборвалась (ошибка протокола, сокет) / the link to the compositor broke (a protocol error, the socket)
pub const CONNECTION_LOST: i32 = 71;
// шелл-ребёнок (переменная окружения) / the child shell (an environment variable)
const CHILD: &str = "PRISM_CHILD";
// почему шелл поднят заново — для тоста / why the shell was brought up again, for the toast
const RESTARTED: &str = "PRISM_RESTARTED";

fn runtime_dir() -> PathBuf {
    PathBuf::from(std::env::var("XDG_RUNTIME_DIR").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| String::from("/tmp")))
}

fn home() -> String {
    std::env::var("HOME").unwrap_or_default()
}

// ~/.local/state/prismshell (или XDG_STATE_HOME) / ~/.local/state/prismshell (or XDG_STATE_HOME)
pub fn state_dir() -> PathBuf {
    let base = std::env::var("XDG_STATE_HOME").ok().filter(|v| !v.is_empty()).unwrap_or_else(|| format!("{}/.local/state", home()));
    PathBuf::from(base).join("prismshell")
}

pub fn crash_log() -> PathBuf {
    state_dir().join("crash.log")
}

// журнал шелла (stdout и stderr сторожа и шелла) / the shell's log (the guard's and the shell's stdout and stderr)
pub fn log_file() -> PathBuf {
    runtime_dir().join("prismshell.log")
}

pub fn is_child() -> bool {
    std::env::var_os(CHILD).is_some()
}

// ─── блокировка: один сторож на сеанс / the lock: one guard per session ───

// эксклюзивный flock, не ждёт; пока файл жив — блокировка держится / an exclusive flock that doesn't wait; held while the file lives
pub fn try_lock() -> Option<File> {
    let f = OpenOptions::new().create(true).truncate(false).write(true).open(runtime_dir().join("prismshell.lock")).ok()?;
    let r = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    (r == 0).then_some(f)
}

// ─── путь к шеллу для сочетаний / the shell's path for shortcuts ───

// бинарник, из которого мы запущены (после переустановки ядро дописывает « (deleted)») / the binary we run from (after a
// reinstall the kernel appends " (deleted)")
pub fn exe() -> PathBuf {
    let p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("prismshell"));
    let s = p.to_string_lossy();
    match s.strip_suffix(" (deleted)") {
        Some(clean) => PathBuf::from(clean),
        None => p,
    }
}

// как звать шелл из сочетаний mango: установленный ~/.local/bin/prismshell, а если его нет — тот, из которого запущены
// how mango's shortcuts call the shell: the installed ~/.local/bin/prismshell, or the one we run from if it's missing
pub fn bin() -> String {
    let home = home();
    if std::path::Path::new(&format!("{home}/.local/bin/prismshell")).exists() {
        return String::from("~/.local/bin/prismshell");
    }
    let exe = exe().to_string_lossy().into_owned();
    let shown = match exe.strip_prefix(&home) {
        Some(rest) if !home.is_empty() && rest.starts_with('/') => format!("~{rest}"),
        _ => exe,
    };
    if shown.chars().all(|c| c.is_ascii_alphanumeric() || "/~._-+".contains(c)) {
        shown
    } else {
        // путь с пробелами и прочим — в кавычках, с $HOME вместо ~ / a path with spaces and such: quoted, $HOME instead of ~
        format!("\"{}\"", shown.replacen('~', "$HOME", 1).replace('"', "\\\""))
    }
}

// ─── журнал падений / the crash log ───

// дописать в журнал падений с временем; журнал больше 512 КБ — остаются последние 256 / append to the crash log with the
// time; past 512 KB only the last 256 stay
pub fn note(text: &str) {
    let path = crash_log();
    let _ = std::fs::create_dir_all(state_dir());
    if std::fs::metadata(&path).map(|m| m.len() > 512 * 1024).unwrap_or(false) {
        if let Ok(old) = std::fs::read(&path) {
            let tail = &old[old.len() - 256 * 1024..];
            let start = tail.iter().position(|b| *b == b'\n').map(|i| i + 1).unwrap_or(0);
            let _ = std::fs::write(&path, &tail[start..]);
        }
    }
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "== {stamp} · pid {}\n{}\n", std::process::id(), text.trim_end());
    }
    eprintln!("prismshell: {}", text.lines().next().unwrap_or(""));
}

// паники — в журнал, с цепочкой вызовов (имена функций; номера строк срезаны вместе с отладочной информацией). Одна и
// та же паника чаще раза в минуту только считается, чтобы журнал не распух
// panics go to the log with the call chain (function names; line numbers are stripped with the debug info). The same panic
// more often than once a minute is only counted so the log doesn't swell
static SEEN: Mutex<Option<HashMap<String, (Instant, u32)>>> = Mutex::new(None);

pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        // (писать ли, сколько повторов пропущено с прошлой записи) / (whether to write, how many repeats were skipped since)
        let (write, skipped) = {
            let mut seen = SEEN.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let map = seen.get_or_insert_with(HashMap::new);
            match map.get_mut(&place) {
                Some(entry) if entry.0.elapsed() < Duration::from_secs(60) => {
                    entry.1 += 1;
                    (false, 0)
                }
                Some(entry) => {
                    let skipped = entry.1;
                    *entry = (Instant::now(), 0);
                    (true, skipped)
                }
                None => {
                    map.insert(place.clone(), (Instant::now(), 0));
                    (true, 0)
                }
            }
        };
        if write {
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string())
                .or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_default();
            let bt = std::backtrace::Backtrace::force_capture().to_string();
            let frames: Vec<&str> = bt.lines().filter(|l| !l.trim().is_empty()).take(70).collect();
            let again = if skipped > 0 { format!(" (+{skipped} раз с прошлой записи / times since the last entry)") } else { String::new() };
            note(&format!("паника в потоке «{thread}» / a panic in thread \"{thread}\": {msg}{again}\n  at {place}\n{}", frames.join("\n")));
        }
        prev(info);
        // паника главного потока: сразу выйти с кодом 101, не давая обработчикам выхода ломать ещё живые потоки (patch 59)
        // a panic in the main thread: leave at once with 101, so the exit handlers don't break the threads still alive (patch 59)
        if std::thread::current().name() == Some("main") {
            amane::exit_now(101);
        }
    }));
}

// ─── ребёнок: подготовка / the child: setting up ───

// в шелле-ребёнке: журнал паник, разрешение сторожу снять потоки при зависании, тост после подъёма
// in the child shell: the panic log, letting the guard take the threads when it hangs, the toast after coming back up
pub fn child_setup() {
    install_panic_hook();
    if is_child() {
        // Yama (ptrace_scope = 1) пускает отладчик только к потомкам; gdb сторожа — не наш предок, поэтому разрешаем
        // именно сторожу и его потомкам / Yama (ptrace_scope = 1) lets a debugger attach only to descendants; the guard's gdb
        // isn't our ancestor, so we allow exactly the guard and its descendants
        unsafe {
            libc::prctl(libc::PR_SET_PTRACER, libc::getppid() as libc::c_ulong, 0, 0, 0);
        }
    }
    if let Ok(why) = std::env::var(RESTARTED) {
        crate::sys::bg(move || {
            std::thread::sleep(Duration::from_secs(3));
            crate::toast::show("info", crate::l10n::vs(
                format!("{} ({why})", crate::l10n::t("шелл упал и был перезапущен")),
                format!("{} ({why}). {}", crate::l10n::t("я упала, но поднялась"), crate::l10n::t("что случилось — в ~/.local/state/prismshell/crash.log"))),
                Duration::from_millis(6000));
        });
    }
}

// перезапуск по просьбе (сочетание, настройки): под сторожем — выйти с кодом 75, без него — по-старому, отдельным процессом
// a restart on request (a shortcut, the settings): under the guard, exit with code 75; without it, the old way, as a separate process
pub fn restart() {
    if is_child() {
        crate::sys::bg(|| {
            std::thread::sleep(Duration::from_millis(300));
            crate::vpn::shutdown();
            amane::exit_now(RESTART);
        });
    } else {
        let exe = exe().to_string_lossy().into_owned();
        let log = log_file().to_string_lossy().into_owned();
        crate::sys::spawn(&["setsid", "sh", "-c", "sleep 0.3; pkill -x prismshell; pkill -x nyashell; sleep 0.5; exec \"$0\" >>\"$1\" 2>&1", &exe, &log]);
    }
}

// ─── сторож / the guard ───

fn ping() -> bool {
    let Ok(mut s) = UnixStream::connect(ipc_socket()) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(4)));
    let _ = s.set_write_timeout(Some(Duration::from_secs(2)));
    if IpcCall::new("ping", &[]).write(&mut s).is_err() || s.shutdown(Shutdown::Write).is_err() {
        return false;
    }
    let mut reply = String::new();
    let _ = s.read_to_string(&mut reply);
    reply.starts_with("pong")
}

// композитор ещё жив? (после выхода из сеанса поднимать шелл некуда) / is the compositor still alive? (after logging out there's
// nowhere to bring the shell up)
fn wayland_alive() -> bool {
    let Ok(display) = std::env::var("WAYLAND_DISPLAY") else { return false };
    let path = if display.starts_with('/') { PathBuf::from(display) } else { runtime_dir().join(display) };
    UnixStream::connect(path).is_ok()
}

// сокет Wayland: (устройство, inode) — у нового композитора он новый, даже с тем же именем / the Wayland socket: (device, inode);
// a new compositor has a new one, even under the same name
fn socket_id() -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let display = std::env::var("WAYLAND_DISPLAY").ok()?;
    let path = if display.starts_with('/') { PathBuf::from(display) } else { runtime_dir().join(display) };
    std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

fn describe(st: &ExitStatus) -> String {
    match (st.code(), st.signal()) {
        (Some(101), _) => String::from("panic"),
        (Some(70), _) => String::from("lost the GPU"),
        (Some(71), _) => String::from("lost the compositor connection"),
        (Some(c), _) => format!("code {c}"),
        (_, Some(libc::SIGKILL)) => String::from("SIGKILL — out of memory?"),
        (_, Some(libc::SIGSEGV)) => String::from("SIGSEGV"),
        (_, Some(libc::SIGABRT)) => String::from("SIGABRT"),
        (_, Some(s)) => format!("signal {s}"),
        _ => String::from("?"),
    }
}

// где стоят потоки зависшего шелла / where a hung shell's threads stand
fn threads_of(pid: u32) -> String {
    let have_gdb = Command::new("sh").args(["-c", "command -v gdb"]).stdout(Stdio::null()).status().map(|s| s.success()).unwrap_or(false);
    if have_gdb {
        let out = Command::new("timeout").args(["40", "gdb", "-p", &pid.to_string(), "-batch", "-nx", "-ex", "set pagination off",
            "-ex", "thread apply all bt 30"]).stdin(Stdio::null()).output();
        if let Ok(o) = out {
            let text = String::from_utf8_lossy(&o.stdout);
            let keep: Vec<&str> = text.lines().filter(|l| l.starts_with('#') || l.starts_with("Thread ")).collect();
            if !keep.is_empty() {
                return keep.join("\n").chars().take(60_000).collect();
            }
        }
    }
    // без gdb: имя потока, состояние и где он ждёт в ядре / without gdb: the thread's name, state and where it waits in the kernel
    let mut out = String::from("(gdb нет — только /proc / no gdb, /proc only)\n");
    if let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/task")) {
        for t in dir.flatten() {
            let p = t.path();
            let comm = std::fs::read_to_string(p.join("comm")).unwrap_or_default();
            let stat = std::fs::read_to_string(p.join("stat")).unwrap_or_default();
            let state = stat.rsplit(')').next().and_then(|r| r.split_whitespace().next()).unwrap_or("?").to_string();
            let wchan = std::fs::read_to_string(p.join("wchan")).unwrap_or_default();
            out += &format!("{} {} {} {}\n", t.file_name().to_string_lossy(), comm.trim(), state, wchan.trim());
        }
    }
    out
}

// последние строки журнала шелла — что он успел сказать перед падением (потерю видеокарты, например, Аманэ пишет только туда)
// the shell log's last lines: what it managed to say before going down (Amane reports a lost GPU, say, only there)
// последние строки своего шелла — из памяти сторожа, а не из общего файла: файл мог переписать чужой запуск, и причина
// падения терялась (неко, 16.12: в записи только «уже запущен») / the own shell's last lines, from the guard's memory, not the
// shared file: a stray start could rewrite the file and the cause of the crash was lost (neko, 16 Dec: only "already running")
static TAIL: std::sync::Mutex<std::collections::VecDeque<String>> = std::sync::Mutex::new(std::collections::VecDeque::new());

fn remember(line: &str) {
    if line.trim().is_empty() {
        return;
    }
    let mut t = TAIL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if t.len() >= 60 {
        t.pop_front();
    }
    t.push_back(line.to_string());
}

fn log_tail(n: usize) -> String {
    let t = TAIL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let from = t.len().saturating_sub(n);
    t.iter().skip(from).map(|l| format!("  | {l}")).collect::<Vec<_>>().join("\n")
}

/*
 * PrismShell (patch 66): сторож больше не сдаётся. Раньше после 5 падений за 2 минуты он писал «больше не поднимаю» и уходил: после сна
 * видеокарта возвращается не сразу, шелл падал при каждом запуске, сторож сдавался, и шелл оставался мёртвым до ручного запуска.
 * Теперь с четвёртого падения подряд перед новым запуском пауза растёт (2, 4, 8, 16 и до 30 с) и не кончается, пока жив композитор
 * PrismShell (patch 66): the guard no longer gives up. It used to write "not bringing it up again" and leave after 5 crashes in 2
 * minutes: after sleep the gpu comes back not at once, the shell crashed at every start, the guard gave up and the shell stayed dead
 * until it was started by hand. Now from the fourth crash in a row the pause before the next start grows (2, 4, 8, 16 and up to 30 s)
 * and never ends while the compositor is alive
 */
fn crash_pause(crashes_in_window: usize) -> Duration {
    if crashes_in_window < 4 {
        return Duration::ZERO;
    }
    Duration::from_secs((2u64 << (crashes_in_window - 4).min(4)).min(30))
}

// ─── журнал шелла через сторожа / the shell's log through the guard ───
// Шелл пишет не прямо в prismshell.log, а в трубу сторожу. Журнал лежит в $XDG_RUNTIME_DIR, а это оперативная память: 9 декабря
// libwayland напечатал одну строку несколько сотен тысяч раз, место кончилось, и шелл падал на первом же eprintln при каждом
// запуске. Теперь сторож схлопывает повторы («…ещё N раз») и держит журнал не больше LOG_CAP, начиная его заново
// The shell writes into a pipe to the guard instead of straight into prismshell.log. The log lives in $XDG_RUNTIME_DIR, which is
// ram: on 9 Dec libwayland printed one line some hundred thousand times, the space ran out and the shell died on its first
// eprintln at every start. Now the guard folds repeats ("…N more times") and keeps the log under LOG_CAP, starting it afresh
const LOG_CAP: u64 = 4 * 1024 * 1024;

struct LogPump {
    last: String,
    repeats: u64,
}

static PUMP: Mutex<LogPump> = Mutex::new(LogPump { last: String::new(), repeats: 0 });

// строка от шелла — в наш stderr (это и есть журнал, его открыл mango или prism.sh) / a line from the shell into our stderr (that is
// the log, opened by mango or prism.sh)
fn log_line(line: &str) {
    remember(line);
    let Ok(mut p) = PUMP.lock() else { return };
    let mut err = std::io::stderr().lock();
    if line == p.last {
        p.repeats += 1;
        return;
    }
    if p.repeats > 0 {
        let _ = writeln!(err, "  …ещё {} раз / {} more times", p.repeats, p.repeats);
        p.repeats = 0;
    }
    p.last = line.to_string();
    let _ = writeln!(err, "{line}");
    // журнал вырос — начать заново (тот же открытый файл: сдвиг общий с тем, кто его открыл) / the log grew too big: start it
    // afresh (the same open file, so the offset is shared with whoever opened it)
    let fd = err.as_raw_fd();
    // SAFETY: fstat/ftruncate/lseek on our own stderr, with a zeroed stat buffer
    unsafe {
        let mut st: libc::stat = std::mem::zeroed();
        if libc::fstat(fd, &mut st) == 0 && (st.st_mode & libc::S_IFMT) == libc::S_IFREG && st.st_size as u64 > LOG_CAP {
            libc::ftruncate(fd, 0);
            libc::lseek(fd, 0, libc::SEEK_SET);
            let _ = writeln!(err, "prismshell: журнал перевалил за {} МБ и начат заново / the log passed {} MB and was started afresh",
                LOG_CAP >> 20, LOG_CAP >> 20);
        }
    }
}

fn pump(pipe: impl Read + Send + 'static) {
    let _ = std::thread::Builder::new().name("guard:log".into()).spawn(move || {
        use std::io::BufRead;
        let mut r = std::io::BufReader::new(pipe);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            match r.read_until(b'\n', &mut buf) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let text = String::from_utf8_lossy(&buf);
                    log_line(text.trim_end_matches('\n'));
                }
            }
        }
    });
}

// главный цикл сторожа; возвращает код выхода / the guard's main loop; returns the exit code
pub fn run() -> i32 {
    let Some(lock) = try_lock() else {
        eprintln!("prismshell уже запущен / prismshell is already running");
        return 0;
    };
    let mut lock = Some(lock);
    // чей композитор: сокет Wayland (устройство и inode), на котором шелл запустился / whose compositor: the Wayland socket
    // (device and inode) the shell started on
    let ours = socket_id();
    if std::env::var_os("XDG_RUNTIME_DIR").is_none() {
        eprintln!("prismshell: нет XDG_RUNTIME_DIR — это не сеанс Wayland / no XDG_RUNTIME_DIR, this isn't a Wayland session");
        return 1;
    }
    let exe = exe();
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let mut crashes: Vec<Instant> = Vec::new();
    let mut why: Option<String> = None;
    loop {
        let mut cmd = Command::new(&exe);
        cmd.args(&args).env(CHILD, "1").env_remove(RESTARTED);
        if let Some(w) = &why {
            cmd.env(RESTARTED, w);
        }
        // шелл не переживает сторожа / the shell doesn't outlive the guard
        unsafe {
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = match cmd.spawn() {
            Ok(c) => c,
            Err(e) => {
                note(&format!("не запустился шелл / the shell didn't start: {e}"));
                return 1;
            }
        };
        // хвост — только этого запуска / the tail: this start's only
        TAIL.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
        if let Some(out) = child.stdout.take() {
            pump(out);
        }
        if let Some(err) = child.stderr.take() {
            pump(err);
        }
        let mut answered = false;
        let mut misses = 0;
        let mut last_ping = Instant::now();
        let mut hung = false;
        let mut bloated = false;
        let mut mem = MemWatch::new();
        let status = loop {
            match child.try_wait() {
                Ok(Some(st)) => break st,
                Ok(None) => {}
                Err(_) => break ExitStatus::from_raw(1 << 8),
            }
            std::thread::sleep(Duration::from_millis(250));
            if hung || last_ping.elapsed() < Duration::from_secs(5) {
                continue;
            }
            last_ping = Instant::now();
            if !bloated && mem.check(child.id()) {
                bloated = true;
                hung = true;
                let _ = child.kill();
                continue;
            }
            if ping() {
                answered = true;
                misses = 0;
            } else if answered {
                misses += 1;
                // 4 промаха подряд ≈ 20 с без ответа / 4 misses in a row ≈ 20 s without an answer
                if misses >= 4 && wayland_alive() {
                    hung = true;
                    note(&format!("шелл завис — 20 с без ответа; потоки / the shell hung, 20 s without an answer; the threads:\n{}",
                        threads_of(child.id())));
                    let _ = child.kill();
                }
            }
        };
        if status.code() == Some(0) {
            return 0;
        }
        if status.code() == Some(RESTART) {
            why = None;
            continue;
        }
        // убит снаружи по-хорошему (pkill, конец сеанса) — не поднимаем / killed politely from outside (pkill, the session's end): stay down
        if !hung && matches!(status.signal(), Some(libc::SIGTERM) | Some(libc::SIGINT) | Some(libc::SIGHUP)) {
            return 0;
        }
        // композитор ушёл — сеанс кончился; но до 10 с ждём: при перезапуске композитора или переключении сеанса сокет возвращается не сразу.
        // Пока ждём, замок отпущен, а ожить должен тот же композитор (тот же сокет): иначе это уже новый вход, и в нём свой шелл.
        // Раньше сторож прошлого сеанса принимал новый mango за «ожил», писал «шелл упал» и поднимал шелл в чужом сеансе, а
        // родной шелл нового сеанса видел замок и уходил (неко, 16.12: плашка о падении и чёрная вспышка при каждом входе)
        // the compositor left: the session is over; but wait up to 10 s: when the compositor restarts or the session switches,
        // the socket comes back not at once. While waiting the lock is let go, and it must be the same compositor (the same
        // socket) that comes back: otherwise it's a new login with a shell of its own. The previous session's guard used to take
        // the new mango for "back", write "the shell went down" and start a shell in someone else's session, while the new
        // session's own shell saw the lock and left (neko, 16 Dec: a crash toast and a black flash at every login)
        let lost = matches!(status.code(), Some(71)) || !wayland_alive();
        if lost {
            lock = None;
        }
        std::thread::sleep(Duration::from_millis(1500));
        let mut waited = 0;
        while !wayland_alive() {
            if waited >= 10 {
                return 0;
            }
            std::thread::sleep(Duration::from_secs(1));
            waited += 1;
        }
        if socket_id() != ours {
            return 0;
        }
        if lock.is_none() {
            match try_lock() {
                Some(l) => lock = Some(l),
                // замок уже у другого шелла / another shell has the lock now
                None => return 0,
            }
        }
        let what = if bloated { String::from("memory") } else if hung { String::from("hang") } else { describe(&status) };
        crashes.retain(|t| t.elapsed() < Duration::from_secs(120));
        crashes.push(Instant::now());
        note(&format!("шелл упал ({what}) — поднимаю снова / the shell went down ({what}), bringing it back up\n\
            последние строки журнала / the log's last lines:\n{}", log_tail(30)));
        let pause = crash_pause(crashes.len());
        if !pause.is_zero() {
            note(&format!("шелл падает слишком часто ({what}): {} падений за 2 минуты — подожду {} с и подниму снова / \
                the shell crashes too often ({what}): {} crashes in 2 minutes, waiting {} s before the next start",
                crashes.len(), pause.as_secs(), crashes.len(), pause.as_secs()));
            std::thread::sleep(pause);
        }
        why = Some(what);
    }
}

// ─── память шелла / the shell's memory ───
// Неко, 19.11: «шелл умирает, не написав лог; видимо, сожрал всю оперативку». Убийца нехватки памяти бьёт SIGKILL, а
// systemd-oomd снимает весь сеанс целиком — вместе со сторожем, так что записать некому. Поэтому сторож следит сам: каждые
// 5 с — память шелла; растёт выше 800 МБ — строчка в журнал падений на каждые следующие 256 МБ (след утечки остаётся, даже
// если всё снесут), а выше предела (PRISM_MEM_LIMIT_MB, по умолчанию треть оперативки, не меньше 1,5 ГБ) — запись и
// перезапуск шелла, пока система не начала тонуть
// Neko, 19 Nov: "the shell dies without writing a log; it probably ate all the RAM". The out-of-memory killer hits with
// SIGKILL, and systemd-oomd takes the whole session down, guard included, so nobody is left to write. So the guard watches
// itself: every 5 s, the shell's memory; above 800 MB, a line in the crash log for every further 256 MB (the leak's trail stays
// even if everything is torn down), and above the limit (PRISM_MEM_LIMIT_MB, a third of RAM by default, at least 1.5 GB), a note
// and a restart of the shell before the system starts to drown
struct MemWatch {
    limit_kb: u64,
    noted_kb: u64,
    // PrismShell (patch 67): open files of the shell, the last count written to the crash log
    noted_fds: usize,
}

// открытые файлы шелла по видам («pipe» ×300, «/dev/dri/renderD128» ×40…) — чтобы утечку было видно по журналу
// the shell's open files by kind ("pipe" ×300, "/dev/dri/renderD128" ×40…), so a leak shows in the log
// случайные хвосты имён («/dev/shm/wlroots-Ab3xQz (deleted)», «…-12345») → «*»: иначе каждый такой файл — своя
// категория, и растущая куча не видна в отчёте (лог краша неко, 14.12: всего 11518, а верхние строки стояли на месте)
// random name tails ("/dev/shm/wlroots-Ab3xQz (deleted)", "…-12345") → "*": otherwise each such file is its own category
// and the growing pile never shows in the report (neko's crash log, 14 Dec: 11518 in total while the top lines stood still)
fn fd_kind(target: &str) -> String {
    let (dir, name) = match target.rfind('/') { Some(i) => target.split_at(i + 1), None => ("", target) };
    // устройства («/dev/dri/renderD128») — имена постоянные / device names are stable
    if dir.starts_with("/dev/") && dir != "/dev/shm/" { return target.to_string() }
    let mut out = String::from(dir);
    let mut tok = String::new();
    let flush = |tok: &mut String, out: &mut String| {
        let digits = tok.chars().filter(|c| c.is_ascii_digit()).count();
        let upper = tok.chars().any(|c| c.is_ascii_uppercase());
        let lower = tok.chars().any(|c| c.is_ascii_lowercase());
        let random = (!tok.is_empty() && digits == tok.len()) || (tok.len() >= 6 && (digits > 0 || (upper && lower)));
        out.push_str(if random { "*" } else { tok });
        tok.clear();
    };
    for c in name.chars() {
        if c.is_ascii_alphanumeric() { tok.push(c) } else { flush(&mut tok, &mut out); out.push(c) }
    }
    flush(&mut tok, &mut out);
    out
}

#[cfg(test)]
#[test]
fn fd_kinds_group() {
    assert_eq!(fd_kind("/dev/shm/wlroots-Ab3xQz (deleted)"), "/dev/shm/wlroots-* (deleted)");
    assert_eq!(fd_kind("/dev/shm/wlroots-AbcXyz (deleted)"), "/dev/shm/wlroots-* (deleted)");
    assert_eq!(fd_kind("/memfd:wayland-cursor (deleted)"), "/memfd:wayland-cursor (deleted)");
    assert_eq!(fd_kind("/dev/dri/renderD128"), "/dev/dri/renderD128");
    assert_eq!(fd_kind("anon_inode"), "anon_inode");
    assert_eq!(fd_kind("/tmp/x-12345"), "/tmp/x-*");
}

fn fds_of(pid: u32) -> (usize, String) {
    let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/fd")) else { return (0, String::new()) };
    let mut kinds: HashMap<String, usize> = HashMap::new();
    let mut total = 0;
    for e in dir.flatten() {
        total += 1;
        let target = std::fs::read_link(e.path()).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default();
        // «pipe:[123]», «socket:[456]» — без номера / without the number
        let mut kind = fd_kind(target.split(":[").next().unwrap_or(""));
        // файлы композитора: раскладка (keymap) или таблица форматов видеокарты — по первым байтам
        // compositor files: a keymap or the GPU format table, told apart by the first bytes
        if kind.starts_with("/dev/shm/wlroots") {
            let mut head = [0u8; 10];
            let keymap = std::fs::File::open(e.path()).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut head)).is_ok()
                && &head == b"xkb_keymap";
            kind.push_str(if keymap { " · keymap" } else { " · dmabuf formats" });
        }
        *kinds.entry(kind).or_default() += 1;
    }
    let mut v: Vec<(String, usize)> = kinds.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    (total, v.iter().take(12).map(|(k, n)| format!("  {n:>5} × {k}")).collect::<Vec<_>>().join("\n"))
}

fn status_kb(path: &str, key: &str) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.lines().find(|l| l.starts_with(key))?.split_whitespace().nth(1)?.parse().ok()
}

impl MemWatch {
    fn new() -> Self {
        let total = status_kb("/proc/meminfo", "MemTotal:").unwrap_or(8 << 20);
        let limit_kb = crate::rename::env("PRISM_MEM_LIMIT_MB").and_then(|v| v.parse::<u64>().ok()).map(|mb| mb << 10)
            .unwrap_or((total / 3).max(1536 << 10));
        MemWatch { limit_kb, noted_kb: 800 << 10, noted_fds: 400 }
    }

    // true: over the limit, the shell has to go
    fn check(&mut self, pid: u32) -> bool {
        let Some(rss) = status_kb(&format!("/proc/{pid}/status"), "VmRSS:") else { return false };
        let avail = status_kb("/proc/meminfo", "MemAvailable:").unwrap_or(0);
        let (fds, kinds) = fds_of(pid);
        if fds >= self.noted_fds + 200 {
            self.noted_fds = fds;
            note(&format!("у шелла много открытых файлов / the shell has many open files: {fds}\n{kinds}"));
        }
        if rss >= self.noted_kb + (256 << 10) {
            self.noted_kb = rss;
            note(&format!("память шелла растёт / the shell's memory grows: {} MB (свободно / available {} MB, предел / limit {} MB)",
                rss >> 10, avail >> 10, self.limit_kb >> 10));
        }
        if rss > self.limit_kb {
            note(&format!("шелл съел {} MB при пределе {} MB — перезапускаю, пока система не утонула; потоки / the shell ate {} MB \
                over the {} MB limit, restarting before the system drowns; the threads:\n{}",
                rss >> 10, self.limit_kb >> 10, rss >> 10, self.limit_kb >> 10, threads_of(pid)));
            return true;
        }
        false
    }
}

// ─── клиент: позвать шелл, а если его нет — запустить / the client: call the shell, and start it if it's missing ───
pub fn connect_or_start() -> std::io::Result<UnixStream> {
    if let Ok(s) = UnixStream::connect(ipc_socket()) {
        return Ok(s);
    }
    // сторожа нет (блокировка свободна) — запускаем, если не вернулись на старый шелл; сторож есть — шелл как раз
    // поднимается, подождём / no guard (the lock is free): start one unless we went back to the old shell; a guard is there:
    // the shell is coming up right now, so wait
    if let Some(lock) = try_lock() {
        drop(lock);
        let back_to_qs = std::path::Path::new(&format!("{}/.config/prismshell/use-qs", home())).exists();
        if back_to_qs || std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Err(std::io::ErrorKind::NotFound.into());
        }
        let log = OpenOptions::new().create(true).append(true).open(log_file())?;
        let mut cmd = Command::new(exe());
        cmd.stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log).env_remove(CHILD);
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        cmd.spawn()?;
    }
    for _ in 0..150 {
        std::thread::sleep(Duration::from_millis(100));
        if let Ok(s) = UnixStream::connect(ipc_socket()) {
            return Ok(s);
        }
    }
    Err(std::io::ErrorKind::TimedOut.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_reasons_read_well() {
        assert_eq!(describe(&ExitStatus::from_raw(101 << 8)), "panic");
        assert_eq!(describe(&ExitStatus::from_raw(libc::SIGKILL)), "SIGKILL — out of memory?");
        assert_eq!(describe(&ExitStatus::from_raw(3 << 8)), "code 3");
    }
}

#[cfg(test)]
mod pause_tests {
    use super::*;

    // no pause for the first crashes, then it grows to a cap and never turns into giving up
    #[test]
    fn the_pause_grows_to_a_cap() {
        let pauses: Vec<u64> = (1..=10).map(|n| crash_pause(n).as_secs()).collect();
        assert_eq!(pauses, vec![0, 0, 0, 2, 4, 8, 16, 30, 30, 30]);
    }
}
