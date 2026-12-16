// запуск системных программ (nmcli, bluetoothctl, pactl, powerprofilesctl…) — общие помощники для сервисов
// running system programs (nmcli, bluetoothctl, pactl, powerprofilesctl…): shared helpers for the services

use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct Out {
    pub ok: bool,
    pub out: String,
    pub err: String,
}

// сколько ждём программу, прежде чем убить её. Раньше ждали вечно: подвисший bluetoothd держал `bluetoothctl`, опрос раз в 10 с
// запускал новый, и потоки с открытыми трубами копились, пока шелл не упирался в предел файлов («Too many open files»), а за ним
// терялись видеокарта и связь с mango (crash.log, декабрь)
// how long a program may run before it's killed. It used to be forever: a stuck bluetoothd held `bluetoothctl`, the 10 s poll
// started another one, and threads with open pipes piled up until the shell hit the open-file limit ("Too many open files"),
// losing the gpu and the link to mango after it (crash.log, December)
const LIMIT: Duration = Duration::from_secs(45);

// запустить и дождаться; аргументы — отдельными строками, без оболочки (пароли и имена сетей с пробелами не ломаются).
// Не дольше LIMIT; pkexec ждёт пароль сколько угодно
// run and wait; arguments are separate strings with no shell in between (passwords and network names with spaces don't break).
// No longer than LIMIT; pkexec waits for the password as long as it takes
pub fn run(args: &[&str]) -> Out {
    let unlimited = args.first().is_some_and(|p| *p == "pkexec");
    run_for(args, if unlimited { None } else { Some(LIMIT) })
}

pub fn run_for(args: &[&str], limit: Option<Duration>) -> Out {
    let fail = |err: String| Out { ok: false, out: String::new(), err };
    let Some((prog, rest)) = args.split_first() else {
        return fail(String::new());
    };
    // своя группа процессов: по таймауту убиваем и внуков (`sh -c "bluetoothctl …"`), иначе они держат трубу открытой
    // a process group of its own: a timeout kills the grandchildren too (`sh -c "bluetoothctl …"`), or they keep the pipe open
    let mut child = match Command::new(prog).args(rest).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .process_group(0).spawn() {
        Ok(c) => c,
        Err(e) => return fail(e.to_string()),
    };
    let reader = |pipe: Option<Box<dyn Read + Send>>| std::thread::Builder::new().name("sys:pipe".into()).spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut p) = pipe {
            let _ = p.read_to_end(&mut buf);
        }
        buf
    });
    let out = reader(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let err = reader(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
    let start = Instant::now();
    let mut nap = Duration::from_millis(2);
    let mut timed_out = false;
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        if limit.is_some_and(|l| start.elapsed() >= l) {
            timed_out = true;
            // SAFETY: kill(2) on our own child's process group, no memory involved
            unsafe { libc::kill(-(child.id() as i32), libc::SIGKILL) };
            break child.wait().ok();
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(50));
    };
    // читатели заканчивают, когда закрывается труба; если внук сбежал из группы и держит её — не ждём его вечно
    // the readers finish when the pipe closes; if a grandchild escaped the group and holds it, don't wait for it forever
    let collect = |h: std::io::Result<std::thread::JoinHandle<Vec<u8>>>| -> Vec<u8> {
        let Ok(h) = h else { return Vec::new() };
        let until = Instant::now() + Duration::from_secs(2);
        while !h.is_finished() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        if h.is_finished() { h.join().unwrap_or_default() } else { Vec::new() }
    };
    let stdout = collect(out);
    let mut stderr = String::from_utf8_lossy(&collect(err)).into_owned();
    if timed_out {
        let secs = limit.unwrap_or_default().as_secs();
        stderr.push_str(&format!("\nprismshell: «{prog}» не ответила за {secs} с / didn't answer in {secs} s"));
    }
    Out {
        ok: !timed_out && status.is_some_and(|s| s.success()),
        out: String::from_utf8_lossy(&stdout).into_owned(),
        err: stderr,
    }
}

// фоновая работа, которой нельзя идти в два потока сразу: пока прошлый опрос не закончился, новый не начинается
// background work that must not run on two threads at once: while the last poll is still going, a new one doesn't start
#[track_caller]
pub fn bg_once(busy: &'static AtomicBool, f: impl FnOnce() + Send + 'static) {
    if busy.swap(true, Ordering::AcqRel) {
        return;
    }
    struct Free(&'static AtomicBool);
    impl Drop for Free {
        fn drop(&mut self) {
            self.0.store(false, Ordering::Release);
        }
    }
    let free = Free(busy);
    bg(move || {
        let _free = free;
        f();
    });
}

// то же через sh -c — для конвейеров; $1, $2… — из `args` / the same via sh -c, for pipelines; $1, $2… come from `args`
pub fn sh(script: &str, args: &[&str]) -> Out {
    let mut all = vec!["sh", "-c", script, "sh"];
    all.extend_from_slice(args);
    run(&all)
}

// то же с пределом времени / the same with a time limit
pub fn sh_for(script: &str, args: &[&str], limit: Duration) -> Out {
    let mut all = vec!["sh", "-c", script, "sh"];
    all.extend_from_slice(args);
    run_for(&all, Some(limit))
}

// запустить и не ждать / start and don't wait
// закончившегося ребёнка ждёт поток: раньше никто не ждал, и зомби копились до выхода шелла (а с ними — счёт процессов)
// a thread waits for the finished child: nobody used to, and zombies piled up until the shell exited (and with them the
// process count)
pub fn spawn(args: &[&str]) {
    if let Some((prog, rest)) = args.split_first() {
        if let Ok(mut child) = Command::new(prog).args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
            std::thread::spawn(move || child.wait());
        }
    }
}

// в отдельном потоке: окно не ждёт медленную программу / on a separate thread: the window doesn't wait for a slow program
// поток назван по файлу, откуда запущен («bg:weather»), — замер (perf.rs) показывает, чей поток ест процессор
// the thread is named after the file that started it ("bg:weather"), so the profiler (perf.rs) shows whose thread eats the
// processor
#[track_caller]
pub fn bg(f: impl FnOnce() + Send + 'static) {
    let file = std::panic::Location::caller().file();
    let stem = std::path::Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or("bg");
    let name: String = format!("bg:{stem}").chars().take(15).collect();
    if std::thread::Builder::new().name(name).spawn(f).is_err() {
        eprintln!("prismshell: не вышло запустить поток / couldn't start a thread");
    }
}

// поля строки `nmcli -t`: «:» внутри значения экранируется как «\:» / the fields of an `nmcli -t` line: ":" inside a value is escaped as "\:"
pub fn fields(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(n) = chars.next() {
                    cur.push(n);
                }
            }
            ':' => out.push(std::mem::take(&mut cur)),
            c => cur.push(c),
        }
    }
    out.push(cur);
    out
}

// ─── свои скрипты шелла: вшиты в бинарник и при запуске кладутся в ~/.local/share/prismshell/scripts (как файл PAM) ───
// ─── the shell's own scripts: built into the binary and put into ~/.local/share/prismshell/scripts at start (like the PAM file) ───
const SCRIPTS: &[(&str, &str)] = &[
    ("mpd-skip.sh", include_str!("../scripts/mpd-skip.sh")),
    ("mpd-shuffle.sh", include_str!("../scripts/mpd-shuffle.sh")),
    // найти и убрать в корзину данные приложения (из старого шелла) / find and trash an app's data (from the old shell)
    ("app-data.sh", include_str!("../scripts/app-data.sh")),
    // скриншоты и запись экрана (из старого шелла) / screenshots and screen recording (from the old shell)
    ("screenshot.sh", include_str!("../scripts/screenshot.sh")),
    ("record.sh", include_str!("../scripts/record.sh")),
    // перезапуск системной службы при любом init и «завершить приложение целиком» (из старого шелла; раньше брались из его
    // папки) / restarting a system service with any init and "kill the whole app" (from the old shell; used to be taken from
    // its folder)
    ("svc.sh", include_str!("../scripts/svc.sh")),
    ("kill-app.sh", include_str!("../scripts/kill-app.sh")),
    // самопроверка: `prismshell selftest` / the self-test: `prismshell selftest`
    ("selftest.sh", include_str!("../scripts/selftest.sh")),
];

fn scripts_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(format!("{home}/.local/share/prismshell/scripts"))
}

pub fn ensure_scripts() {
    let d = scripts_dir();
    let _ = std::fs::create_dir_all(&d);
    for (name, body) in SCRIPTS {
        let p = d.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(*body) {
            let _ = std::fs::write(&p, body);
        }
    }
}

// ─── Немо под шелл: обёртки, действия ПКМ, память вкладок, шаблоны (перенесено из старого шелла, папка files/) ───
// Кладутся в ~/.local/share/prismshell/files, а files-setup.sh раскладывает их Немо: действия — в ~/.local/share/nemo/actions,
// ярлыки «архив как папка» и Немо с памятью, расширение памяти вкладок, шаблоны «Создать документ»
// ─── Nemo for the shell: wrappers, right-click actions, tab memory, templates (moved from the old shell, the files/ folder) ───
// Put into ~/.local/share/prismshell/files, and files-setup.sh lays them out for Nemo: actions into ~/.local/share/nemo/actions,
// the "archive as folder" and remembering-Nemo shortcuts, the tab-memory extension, the "New document" templates
const FILES: &[(&str, &[u8])] = &[
    ("files-setup.sh", include_bytes!("../files/files-setup.sh")),
    ("nemo-open.sh", include_bytes!("../files/nemo-open.sh")),
    ("archive-open.sh", include_bytes!("../files/archive-open.sh")),
    ("nyarc.sh", include_bytes!("../files/nyarc.sh")),
    ("nyarc.py", include_bytes!("../files/nyarc.py")),
    ("nemo-ext/nyash-memory.py", include_bytes!("../files/nemo-ext/nyash-memory.py")),
    ("actions/nyash-copy-path.nemo_action", include_bytes!("../files/actions/nyash-copy-path.nemo_action")),
    ("actions/nyash-browse-archive.nemo_action", include_bytes!("../files/actions/nyash-browse-archive.nemo_action")),
    ("actions/nyash-extract-here.nemo_action", include_bytes!("../files/actions/nyash-extract-here.nemo_action")),
    ("templates/blank.odt", include_bytes!("../files/templates/blank.odt")),
    ("templates/blank.ods", include_bytes!("../files/templates/blank.ods")),
    ("templates/blank.odp", include_bytes!("../files/templates/blank.odp")),
];

pub fn files_dir() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(format!("{home}/.local/share/prismshell/files"))
}

// разложить файлы (только изменившиеся) и настроить Немо — в фоне / lay the files out (only the changed ones) and set Nemo up,
// in the background
pub fn ensure_files() {
    let d = files_dir();
    for (name, body) in FILES {
        let p = d.join(name);
        if std::fs::read(&p).ok().as_deref() == Some(*body) {
            continue;
        }
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let _ = std::fs::write(&p, body);
    }
    let setup = d.join("files-setup.sh").to_string_lossy().into_owned();
    let lang = if crate::l10n::english() { "en" } else { "ru" };
    bg(move || {
        run(&["sh", &setup, lang]);
    });
}

pub fn script(name: &str) -> String {
    scripts_dir().join(name).to_string_lossy().into_owned()
}

// показ без настоящих устройств (песочница, снимки): PRISM_DEMO_DEVICES=1 — выдуманные сети Wi-Fi, устройства Bluetooth и
// звука, опрос системы для них выключен / showing without real devices (a sandbox, screenshots): PRISM_DEMO_DEVICES=1 gives
// made-up Wi-Fi networks, Bluetooth and audio devices, and their system polling is off
pub fn demo_devices() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("PRISM_DEMO_DEVICES").is_ok_and(|v| !v.is_empty() && v != "0"))
}

// «никогда» для таймеров опроса в показе / "never" for polling timers in a demo
pub fn far_future() -> std::time::Instant {
    std::time::Instant::now() + std::time::Duration::from_secs(60 * 60 * 24 * 365)
}

#[cfg(test)]
mod run_tests {
    use super::*;

    #[test]
    fn output_comes_back() {
        let o = run(&["sh", "-c", "echo hi; echo oops >&2; exit 3"]);
        assert!(!o.ok);
        assert_eq!(o.out, "hi\n");
        assert_eq!(o.err, "oops\n");
    }

    // внук (`sh -c "sleep …"`) убивается вместе с ребёнком, и мы не ждём его трубу / the grandchild dies with the child and we
    // don't wait on its pipe
    #[test]
    fn a_stuck_program_is_killed() {
        let start = Instant::now();
        let o = run_for(&["sh", "-c", "sleep 30 & sleep 30"], Some(Duration::from_millis(300)));
        assert!(!o.ok);
        assert!(start.elapsed() < Duration::from_secs(5), "{:?}", start.elapsed());
    }

    #[test]
    fn one_poll_at_a_time() {
        static BUSY: AtomicBool = AtomicBool::new(false);
        static RAN: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        for _ in 0..5 {
            bg_once(&BUSY, || {
                RAN.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(300));
            });
        }
        std::thread::sleep(Duration::from_millis(500));
        assert_eq!(RAN.load(Ordering::SeqCst), 1);
        assert!(!BUSY.load(Ordering::SeqCst));
        bg_once(&BUSY, || {
            RAN.fetch_add(1, Ordering::SeqCst);
        });
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(RAN.load(Ordering::SeqCst), 2);
    }
}
