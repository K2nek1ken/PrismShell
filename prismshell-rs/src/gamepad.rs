// PrismShell (patch 66): геймпад как ввод. ext-idle-notify считает только ввод, который видит композитор, а геймпад читают сами
// игры, прямо из /dev/input: для композитора его нет, и экран гас посреди игры (приходилось включать «не гасить» руками).
// Здесь следим за /dev/input/js* (ядро: модуль joydev, права даёт сеанс) и запоминаем время последнего нажатия или сильного хода
// стика; сам простой считает idle.rs.
// PrismShell (patch 66): a gamepad as input. ext-idle-notify counts only the input the compositor sees, while games read a gamepad
// themselves, straight from /dev/input: for the compositor it does not exist, and the screen went dark in the middle of a game (the
// "keep awake" had to be turned on by hand). This watches /dev/input/js* (the kernel's joydev module, the session gives the access)
// and remembers the time of the last press or strong stick move; idle.rs does the idle counting.

use std::fs::File;
use std::io::Read;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

// struct js_event: время (u32), значение (i16), тип (u8), номер (u8) / time (u32), value (i16), type (u8), number (u8)
const EVENT: usize = 8;
const BUTTON: u8 = 0x01;
const AXIS: u8 = 0x02;
const INIT: u8 = 0x80;
// ход стика меньше этого — дрейф, а не игра (оси от −32767 до 32767) / a stick move below this is drift, not play (axes run −32767 to 32767)
const STRONG: i16 = 12_000;

// мс от старта шелла до последней активности; 0 — не было / ms from the shell's start to the last activity; 0 means none
static LAST: AtomicU64 = AtomicU64::new(0);
static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn now_ms() -> u64 {
    START.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}

// играли ли на геймпаде за последнее время / has a gamepad been played within the last while
pub fn active_within(span: Duration) -> bool {
    let last = LAST.load(Ordering::Relaxed);
    last != 0 && now_ms().saturating_sub(last) <= span.as_millis() as u64
}

// есть ли среди событий настоящее нажатие или сильный ход стика; начальные события при подключении (INIT) не считаются
// whether the events hold a real press or a strong stick move; the initial events sent on opening (INIT) don't count
pub fn is_activity(bytes: &[u8]) -> bool {
    bytes.chunks_exact(EVENT).any(|event| {
        let value = i16::from_le_bytes([event[4], event[5]]);
        let kind = event[6];
        if kind & INIT != 0 {
            return false;
        }
        match kind & !INIT {
            BUTTON => true,
            AXIS => value.unsigned_abs() >= STRONG as u16,
            _ => false,
        }
    })
}

fn open_all() -> Vec<File> {
    let Ok(dir) = std::fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    dir.flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("js"))
        .filter_map(|entry| std::fs::OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(entry.path()).ok())
        .collect()
}

// читает всё, что накопилось, и говорит, была ли активность / reads whatever has piled up and says whether there was activity
fn drain(file: &mut File) -> bool {
    let mut active = false;
    let mut buf = [0u8; EVENT * 32];
    while let Ok(count) = file.read(&mut buf) {
        if count == 0 {
            break;
        }
        active |= is_activity(&buf[..count]);
    }
    active
}

pub fn start() {
    let _ = std::thread::Builder::new().name(String::from("Gamepad")).spawn(|| {
        let mut files = open_all();
        let mut rescanned = Instant::now();
        loop {
            if files.is_empty() {
                // геймпады подключают и отключают: раз в несколько секунд смотрим заново / gamepads come and go: look again every few seconds
                std::thread::sleep(Duration::from_secs(5));
                files = open_all();
                continue;
            }
            let mut fds: Vec<libc::pollfd> = files.iter().map(|f| libc::pollfd { fd: f.as_raw_fd(), events: libc::POLLIN, revents: 0 }).collect();
            let ready = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, 5000) };
            if ready > 0 {
                let mut gone = false;
                for (file, fd) in files.iter_mut().zip(&fds) {
                    if fd.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
                        gone = true;
                    } else if fd.revents & libc::POLLIN != 0 && drain(file) {
                        LAST.store(now_ms(), Ordering::Relaxed);
                    }
                }
                // геймпад отключили — открыть заново то, что осталось / a gamepad was unplugged: open again what is left
                if gone {
                    files = open_all();
                }
            }
            if rescanned.elapsed() > Duration::from_secs(30) {
                rescanned = Instant::now();
                files = open_all();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(value: i16, kind: u8, number: u8) -> [u8; EVENT] {
        let v = value.to_le_bytes();
        [0, 0, 0, 0, v[0], v[1], kind, number]
    }

    // a press and a strong stick move count; drift, a release-less init event and nonsense don't
    #[test]
    fn only_real_play_is_activity() {
        assert!(is_activity(&event(1, BUTTON, 0)));
        assert!(is_activity(&event(0, BUTTON, 0)), "a release is play too");
        assert!(is_activity(&event(-30000, AXIS, 1)));
        assert!(!is_activity(&event(900, AXIS, 1)), "stick drift");
        assert!(!is_activity(&event(1, BUTTON | INIT, 0)), "the initial events sent on opening");
        assert!(!is_activity(&event(30000, AXIS | INIT, 0)));
        assert!(!is_activity(&[1, 2, 3]));

        let mut two = Vec::new();
        two.extend_from_slice(&event(900, AXIS, 0));
        two.extend_from_slice(&event(1, BUTTON, 2));
        assert!(is_activity(&two));
    }

    // a file of events (a stand-in for /dev/input/js0) is read to its end
    #[test]
    fn drains_a_device_file() {
        let path = std::env::temp_dir().join(format!("prism-js-test-{}", std::process::id()));
        std::fs::write(&path, [event(900, AXIS, 0), event(1, BUTTON, 3)].concat()).unwrap();
        let mut file = File::open(&path).unwrap();
        assert!(drain(&mut file));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn recent_activity_is_told_from_old() {
        LAST.store(0, Ordering::Relaxed);
        assert!(!active_within(Duration::from_secs(60)));
        LAST.store(now_ms(), Ordering::Relaxed);
        assert!(active_within(Duration::from_secs(60)));
    }
}
