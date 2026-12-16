// prismshell на Аманэ — точка входа.
//   prismshell                — запустить шелл
//   prismshell ipc <имя> […]  — команда запущенному шеллу (для горячих клавиш mango), например: prismshell ipc launcher
// prismshell on Amane: the entry point.
//   prismshell                — start the shell
//   prismshell ipc <name> […] — a command to the running shell (for mango hotkeys), e.g.: prismshell ipc launcher

mod mangodialect;
mod greeter;
mod mangoipc;
mod fm;
mod rename;
mod apps;
mod appicon;
mod gamepad;
mod wave;
mod now;
mod look;
mod nyacoins;
mod floppy;
mod bar;
mod objects;
mod binds;
mod calc;
mod carrier;
mod cursor;
mod dash;
mod deco;
mod shapes;
mod parts;
mod desk;
mod desk_w;
mod sysinfo;
mod sysmon;
mod weather;
mod bt;
mod btbus;
mod kit;
mod net;
mod power;
mod qs;
mod quick;
mod recent;
mod settings;
mod showcase;
mod sound;
mod sparkle;
mod sys;
mod barpop;
mod calcapp;
mod coverparts;
mod gencover;
mod glass;
mod clipboard;
mod favgrid;
mod favs;
mod fonts;
mod frame;
mod guard;
mod l10n;
mod icons;
mod iconshape;
mod pwshapes;
mod idle;
mod keys;
mod launcher;
mod lock;
mod mango;
mod mangocfg;
mod morph;
mod motion;
mod mpd;
mod audiofx;
mod musicfx;
mod eq;
mod lyrics;
mod loading;
mod model3d;
mod shotedit;
mod gifanim;
mod session;
mod peek;
mod videowall;
mod model3d_load;
mod kitty;
mod fish;
mod user;
mod display;
mod nightlight;
mod defapps;
mod apptheme;
mod removable;
mod sounds;
mod perf;
mod tint;
mod region;
mod music;
mod menu;
mod note;
mod notif;
mod osd;
mod polkit;
mod palette;
mod forms;
mod particles;
mod picker;
mod popup;
mod powermenu;
mod state;
mod theme;
mod toast;
mod tray;
mod ui;
mod visualizer;
mod vpn;
mod vpncfg;
mod vpnparse;
mod vpnui;
mod vpnwin;
mod devwin;
mod wallpaper;

use std::io::{Read, Write};
use std::net::Shutdown;

use amane::{App, IpcCall};

use crate::theme::font;

/*
 * PrismShell: замер старта. С PRISM_STARTUP=1 каждый синхронный шаг перед первым окном пишет в журнал, сколько он длился:
 * по этим строкам видно, что именно держит запуск (снимать на своём железе)
 * PrismShell: the start-up timing. With PRISM_STARTUP=1 every synchronous step before the first window logs how long it took:
 * those lines show what holds the start-up (take them on your own hardware)
 */
macro_rules! step {
    ($name:expr, $e:expr) => {{
        let started = std::time::Instant::now();
        let done = $e;
        if std::env::var_os("PRISM_STARTUP").is_some() {
            eprintln!("startup: {:>6} ms  {}", started.elapsed().as_millis(), $name);
        }
        done
    }};
}

// PrismShell (patch 67): мягкий предел открытых файлов часто 1024, а видеокарта, wayland и трубы опросчиков делят его на всех.
// Поднимаем до жёсткого (так делают и браузеры, и игры): до него далеко, и сторож успевает записать, если что-то течёт
// PrismShell (patch 67): the soft open-file limit is often 1024, and the gpu, wayland and the pollers' pipes all share it. Raise it
// to the hard limit (browsers and games do the same): that's far away, and the guard gets to write it down if something leaks
fn raise_file_limit() {
    // SAFETY: getrlimit/setrlimit with a plain struct on the stack
    unsafe {
        let mut lim = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) == 0 && lim.rlim_cur < lim.rlim_max {
            lim.rlim_cur = lim.rlim_max.min(65536);
            libc::setrlimit(libc::RLIMIT_NOFILE, &lim);
        }
    }
}

const BRIGHTNESS_TEST: &str = r#"
out="$HOME/prismshell-brightness.txt"
exec > >(tee "$out") 2>&1
echo "== prismshell brightness-test $(date '+%F %T')"
echo "user: $(id -un), groups: $(id -nG)"
echo "XDG_SESSION_ID=${XDG_SESSION_ID:-<пусто/empty>}"
loginctl show-session "${XDG_SESSION_ID:-auto}" -p Id -p Active -p State -p Seat -p Type -p Class -p Remote 2>&1 | sed 's/^/  /'
echo "loginctl list-sessions:"; loginctl list-sessions --no-legend 2>&1 | sed 's/^/  /'
ls /sys/class/backlight/ >/dev/null 2>&1 || { echo "нет /sys/class/backlight / no backlight dir"; exit 1; }
for d in /sys/class/backlight/*; do
  [ -e "$d/brightness" ] || { echo "нет подсветок / no backlights"; continue; }
  n=$(basename "$d"); max=$(cat "$d/max_brightness"); cur=$(cat "$d/brightness"); act=$(cat "$d/actual_brightness" 2>/dev/null)
  echo; echo "== $n: max=$max brightness=$cur actual=$act type=$(cat "$d/type" 2>/dev/null)"
  ls -l "$d/brightness" | sed 's/^/  /'
  lvl=$(( max / 2 )); [ "$cur" = "$lvl" ] && lvl=$(( max / 3 ))
  chk() { sleep 0.2; now=$(cat "$d/brightness"); if [ "$now" = "$lvl" ]; then echo "  -> ok ($now)"; else echo "  -> НЕ сработало / didn't work ($now, want $lvl)"; fi; }
  echo "1) logind, session/auto:"
  busctl --system call org.freedesktop.login1 /org/freedesktop/login1/session/auto org.freedesktop.login1.Session SetBrightness ssu backlight "$n" "$lvl" 2>&1 | sed 's/^/  /'; chk
  echo "$cur" > /dev/null; busctl --system call org.freedesktop.login1 /org/freedesktop/login1/session/auto org.freedesktop.login1.Session SetBrightness ssu backlight "$n" "$cur" >/dev/null 2>&1
  if [ -n "$XDG_SESSION_ID" ]; then
    p=$(busctl --system call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager GetSession s "$XDG_SESSION_ID" 2>&1 | awk '{print $2}' | tr -d '"')
    echo "2) logind, $p:"
    busctl --system call org.freedesktop.login1 "$p" org.freedesktop.login1.Session SetBrightness ssu backlight "$n" "$lvl" 2>&1 | sed 's/^/  /'; chk
    busctl --system call org.freedesktop.login1 "$p" org.freedesktop.login1.Session SetBrightness ssu backlight "$n" "$cur" >/dev/null 2>&1
  fi
  echo "3) brightnessctl:"
  if command -v brightnessctl >/dev/null; then brightnessctl -d "$n" set "$lvl" 2>&1 | sed 's/^/  /'; chk; brightnessctl -q -d "$n" set "$cur"; else echo "  нет brightnessctl / not installed"; fi
  echo "4) запись в файл / writing the file:"
  ( echo "$lvl" > "$d/brightness" ) 2>&1 | sed 's/^/  /'; chk
  ( echo "$cur" > "$d/brightness" ) 2>/dev/null
done
echo; echo "отчёт / report: $out"
"#;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    // экран входа: greetd зовёт `prismshell greeter` — ни сторожа, ни переездов, ни сервисов сеанса (greeter.rs)
    // the login screen: greetd calls `prismshell greeter`: no guard, no migrations, no session services (greeter.rs)
    if args.first().map(String::as_str) == Some("greeter") {
        greeter::run();
        return;
    }
    if matches!(args.first().map(String::as_str), Some("--version" | "-V")) {
        println!("prismshell {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    // самопроверка (scripts/selftest.sh): открывает части шелла и пишет отчёт / the self-test: opens the shell's parts, writes a report
    if args.first().map(String::as_str) == Some("selftest") {
        sys::ensure_scripts();
        let st = std::process::Command::new("bash").arg(sys::script("selftest.sh")).args(&args[1..])
            .env("PRISM_BIN", std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| String::from("prismshell")))
            .status();
        std::process::exit(st.ok().and_then(|s| s.code()).unwrap_or(1));
    }
    // проверка яркости (неко, 15.12: «до сих пор не могу изменить яркость»): каждый способ по очереди, с ошибками, и
    // возвращает яркость как было. Запускать из терминала в своём сеансе: `prismshell brightness-test`
    // the brightness check (neko, 15 Dec: "I still can't change the brightness"): every way in turn, with its errors, and the
    // brightness put back as it was. Run from a terminal in your own session: `prismshell brightness-test`
    if args.first().map(String::as_str) == Some("brightness-test") {
        let st = std::process::Command::new("bash").arg("-c").arg(BRIGHTNESS_TEST).status();
        std::process::exit(st.ok().and_then(|s| s.code()).unwrap_or(1));
    }
    if args.first().map(String::as_str) == Some("ipc") {
        std::process::exit(ipc_client(&args[1..]));
    }
    // сборщик замера — отдельный процесс, переживает шелл (perf.rs) / the profiler's collector, its own process that outlives the shell
    if args.first().map(String::as_str) == Some("tint-test") {
        std::process::exit(tint::test_cli(&args[1..]));
    }
    if args.first().map(String::as_str) == Some("perf-run") {
        std::process::exit(perf::run_detached(&args[1..]));
    }
    // перевести сочетания в конфиге mango на новый шелл и выйти (шелл и сам делает это при запуске)
    // move the mango config's shortcuts to the new shell and exit (the shell also does it itself at start)
    // вручную: конфиг — на язык mango, что лежит на диске (запущенный старый mango до перезахода его уже не поймёт).
    // Обычно не нужно: шелл переводит конфиг сам при первом запуске с новым mango и просит mango перечитать его
    // by hand: the config into the language of the mango on disk (a running old mango won't understand it until the next login).
    // Usually not needed: the shell converts it itself on the first start with the new mango and asks mango to re-read it
    if args.first().map(String::as_str) == Some("migrate-mango-config") {
        mangodialect::migrate_to(mangodialect::on_disk());
        return;
    }
    if args.first().map(String::as_str) == Some("migrate-binds") {
        mangodialect::migrate();
        mangocfg::rename_old_names();
        mangocfg::ensure_layer_rules();
        mangocfg::migrate_binds();
        return;
    }
    // переезд с имени nyashell: старые папки — на новые места, на старых — ссылки (rename.rs)
    // the move off the nyashell name: old folders go to their new places, links stay at the old ones (rename.rs)
    rename::migrate();
    // своя папка настроек; при первом запуске данные копируются из папки старого шелла (theme.rs)
    // the shell's own settings folder; on the first start the data is copied from the old shell's folder (theme.rs)
    theme::migrate_from_qs();
    // первый запуск — сторож: сам шелл живёт его ребёнком и поднимается снова, если упал или завис (guard.rs)
    // the first start is the guard: the shell itself lives as its child and comes back up if it crashes or hangs (guard.rs)
    if !guard::is_child() {
        std::process::exit(guard::run());
    }
    guard::child_setup();
    raise_file_limit();
    perf::on_start();
    lock::login_reveal();

    // PAM экрана блокировки берёт имя из USER — если сеанс его не задал, берём из системы (пока потоков ещё нет)
    // the lock screen's PAM takes the name from USER: if the session didn't set it, ask the system (no threads yet)
    if std::env::var("USER").map(|u| u.is_empty()).unwrap_or(true) {
        let name = sys::run(&["id", "-un"]).out.trim().to_string();
        if !name.is_empty() {
            unsafe { std::env::set_var("USER", name) };
        }
    }
    // Qt-программам — тема через qt6ct, если среда сама ничего не выбрала (тоже до потоков) / Qt apps get the theme through
    // qt6ct unless the environment chose something itself (also before any threads)
    apptheme::qt_env_early();
    // настройки нужны раньше первого окна (кроссфейд, простой) / the settings are needed before the first window (crossfade, idle)
    step!("drop(<theme::Theme as amane::Service>::read())", drop(<theme::Theme as amane::Service>::read()));
    step!("lock::ensure_pam()", lock::ensure_pam());
    step!("keys::migrate_overrides()", keys::migrate_overrides());
    step!("sys::ensure_scripts()", sys::ensure_scripts());
    step!("sys::ensure_files()", sys::ensure_files());
    step!("fonts::ensure()", fonts::ensure());
    step!("palette::migrate()", palette::migrate());
    step!("session_env()", session_env());
    // свой курсор Nya в цветах палитры (собирается в фоне) / our own Nya cursor in the palette's colours (built in the background)
    step!("cursor::refresh(&<theme::Theme as amane::Service", cursor::refresh(&<theme::Theme as amane::Service>::read()));
    // значок и ярлык настроек в цветах палитры / the settings icon and shortcut in the palette's colours
    step!("appicon::refresh(&<theme::Theme as amane::Servic", appicon::refresh(&<theme::Theme as amane::Service>::read()));
    // конфиг mango — на язык установленного mango (0.19 переименовал ключи) / the mango config into the installed mango's language
    // mango прочитал конфиг на старом языке ещё до нас: после перевода — перечитать (и погасить плашку ошибок)
    // mango read the config in the old language before we started: after converting, re-read it (and hide the error banner)
    step!("mangodialect::migrate()", if mangodialect::migrate() > 0 {
        mangoipc::run(&["dispatch", "reload_config"]);
    });
    step!("mangocfg::rename_old_names()", mangocfg::rename_old_names());
    step!("mangocfg::ensure_layer_rules()", mangocfg::ensure_layer_rules());
    step!("mangocfg::migrate_binds()", mangocfg::migrate_binds());
    step!("mangocfg::fix_long_lines()", mangocfg::fix_long_lines());
    // главное — с клавиатуры сразу: недостающие сочетания по умолчанию (Super+I — настройки…), один раз
    // the main things from the keyboard right away: missing default shortcuts (Super+I for the settings…), once
    step!("keys::ensure_defaults()", keys::ensure_defaults());
    step!("mangocfg::start()", mangocfg::start());
    step!("nightlight::start()", nightlight::start());
    step!("defapps::run_once()", defapps::run_once());
    step!("removable::start()", removable::start());
    step!("polkit::start()", polkit::start());
    step!("palette::start()", palette::start());
    step!("mpd::resume_after_login()", mpd::resume_after_login());
    step!("session::restore_after_login()", session::restore_after_login());
    // кроссфейд в конце трека делает сам MPD — выставляем из настроек / MPD does the end-of-track crossfade itself: set it from the settings
    step!("sys::spawn(&[\"mpc\", \"-q\", \"crossfade\", &mp", sys::spawn(&["mpc", "-q", "crossfade", &mpd::crossfade().to_string()]));
    // эквалайзер был включён — поднять / the equaliser was on: bring it up
    step!("eq::restore()", eq::restore());
    step!("gamepad::start()", gamepad::start());
    step!("idle::start()", idle::start());
    step!("lock::watch_logind()", lock::watch_logind());
    step!("lock::relock_if_marked()", lock::relock_if_marked());
    step!("vpn::start()", vpn::start());
    // тема, обои и аватар — для экрана входа (если он наш) / the theme, wallpaper and avatar for the login screen (if it's ours)
    step!("greeter::export_loop()", greeter::export_loop());

    App::new()
        .font(font())
        .lock(lock::view)
        // порядок важен: окна одного слоя композитор кладёт в порядке появления
        // the order matters: the compositor stacks windows of one layer in the order they appear
        // накладка темноты — первой: на входе в сеанс она должна лечь раньше, чем покажутся обои и панель (lock::login_reveal);
        // слой Overlay всё равно выше всех прочих слоёв / the dark cover first: on login it must land before the wallpaper and
        // the bar show (lock::login_reveal); the Overlay layer is above every other layer anyway
        .window_per_monitor(lock::reveal_view)
        .window_per_monitor(morph::view)
        .window_per_monitor(wallpaper::view)
        .window_per_monitor(desk::back_view)
        .window_per_monitor(particles::view)
        .window_per_monitor(desk::view)
        .window_per_monitor(visualizer::view_bottom)
        .window_per_monitor(visualizer::view_top)
        .window_per_monitor(frame::edge_top)
        .window_per_monitor(frame::edge_left)
        .window_per_monitor(frame::edge_right)
        .window_per_monitor(bar::view)
        .window_per_monitor(bar::layout_toast)
        .window_per_monitor(frame::view)
        .window(menu::catcher)
        .window(dash::trigger)
        .window(dash::view)
        .window_per_monitor(barpop::view)
        .window_per_monitor(sysmon::view)
        .window_per_monitor(peek::view)
        .window(osd::view)
        .window(notif::view)
        .window(menu::view)
        .window(menu::flyout)
        .window(quick::view)
        .window(launcher::view)
        .window(clipboard::view)
        .window(calcapp::view)
        .window(powermenu::view)
        .window(toast::view)
        .window(picker::view)
        .window(polkit::view)
        // волна гашения — последней, поверх всех окон слоя / the screen-off wave last, above every window of the layer
        .window_per_monitor(wave::view)
        // накладка выхода из блокировки — тает поверх живого стола / the lock's way-out cover melts over the live desktop
        .window_per_monitor(region::view)
        .ipc("launcher", |_| {
            launcher::toggle();
            String::from("ok")
        })
        .ipc("open", |args| {
            match args.first().and_then(|a| crate::apps::App::parse(a)) {
                Some(app) => {
                    crate::apps::open(app);
                    String::from("ok")
                }
                None => String::from("wifi | bt | audio | notifs | power | vpn"),
            }
        })
        // окошки панели без щелчка — для самопроверки (scripts/selftest.sh) / the bar's popups without a click, for the
        // self-test (scripts/selftest.sh)
        .ipc("pop", |args| {
            use crate::state::Pop;
            let pop = match args.first().map(String::as_str) {
                Some("qs") => Pop::Qs,
                Some("wifi") => Pop::Wifi,
                Some("bt") => Pop::Bt,
                Some("audio") => Pop::Audio,
                Some("battery") => Pop::Battery,
                Some("notifs") => Pop::Notifs,
                Some("vpn") => Pop::Vpn,
                Some("close") => {
                    crate::barpop::close();
                    return String::from("ok");
                }
                _ => return String::from("pop [qs | wifi | bt | audio | battery | notifs | vpn | close]"),
            };
            let mon = {
                let m = <crate::mango::Mango as amane::Service>::read();
                m.clients.iter().find(|c| c.focused).map(|c| c.monitor.clone()).or_else(|| m.tags.keys().next().cloned()).unwrap_or_default()
            };
            crate::barpop::toggle(pop, &mon, crate::barpop::command_x(pop));
            String::from("ok")
        })
        // закрыть все окошки панели, меню и дашборд разом / close every bar popup, menu and the dashboard at once
        .ipc("closeall", |_| {
            <crate::state::Ui as amane::Service>::write().close_all();
            crate::barpop::close();
            crate::powermenu::close();
            crate::picker::close();
            crate::sysmon::close();
            crate::dash::close();
            // окна-менеджеры шелла (чужие окна не трогаем) / the shell's manager windows (other windows are left alone)
            for id in [crate::settings::ID, crate::music::ID, "prismshell-wifi", "prismshell-bt", "prismshell-audio", "prismshell-notifs",
                       "prismshell-power", "prismshell-vpn"] {
                amane::close_window(id);
            }
            String::from("ok")
        })
        // здоровье шелла для самопроверки: открытые файлы, память, потоки / the shell's health for the self-test: open files,
        // memory, threads
        .ipc("health", |_| {
            let st = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
            let get = |k: &str| st.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).unwrap_or("?").to_string();
            let fds = std::fs::read_dir("/proc/self/fd").map(|d| d.count()).unwrap_or(0);
            format!("pid={} fds={} rss_kb={} threads={}", std::process::id(), fds, get("VmRSS:"), get("Threads:"))
        })
        // свой файловый менеджер: `prismshell ipc files [путь]` / our file manager: `prismshell ipc files [path]`
        .ipc("files", |args| {
            fm::open(args.first().cloned());
            String::from("ok")
        })
        .ipc("dashboard", |_| {
            crate::dash::toggle();
            String::from("ok")
        })
        .ipc("dnd", |_| {
            crate::notif::toggle_dnd();
            String::from("ok")
        })
        // закрыть / завершить окно в фокусе; полноэкранное — двойным нажатием / close / kill the focused window; a fullscreen one on a double press
        .ipc("close", |_| mango::close_focused(false))
        .ipc("kill", |_| mango::close_focused(true))
        // меню питания; с действием — сразу на его подтверждении / the power menu; with an action, straight at its confirmation
        .ipc("power", |args| {
            match args.first().map(String::as_str) {
                None => powermenu::toggle(),
                Some("lock") => powermenu::open_with(Some(powermenu::Act::Lock)),
                Some("sleep") => powermenu::open_with(Some(powermenu::Act::Sleep)),
                Some("logout") => powermenu::open_with(Some(powermenu::Act::Logout)),
                Some("reboot") => powermenu::open_with(Some(powermenu::Act::Reboot)),
                Some("poweroff") => powermenu::open_with(Some(powermenu::Act::Poweroff)),
                Some(_) => return String::from("power [lock | sleep | logout | reboot | poweroff]"),
            }
            String::from("ok")
        })
        // настройки; с разделом — сразу на нём / the settings; with a section, straight at it
        .ipc("settings", |args| {
            let sec = args.first().and_then(|a| settings::Section::parse(a));
            if args.first().is_some() && sec.is_none() {
                return String::from("settings [look | text | bar | windows | input | screen | lock | power | music | notifs | system | keys | about]");
            }
            settings::open(sec);
            String::from("ok")
        })
        // музыка; со страницей — сразу на ней / music; with a page, straight at it
        .ipc("music", |args| {
            let page = match args.first().map(String::as_str) {
                None => None,
                Some("now") => Some(music::Page::Now),
                Some("queue") => Some(music::Page::Queue),
                Some("library") | Some("lib") => Some(music::Page::Library),
                Some("playlists") | Some("lists") => Some(music::Page::Lists),
                Some("sound") | Some("audio") => Some(music::Page::Sound),
                Some("toggle") => { mpd::toggle(); return String::from("ok"); }
                Some("next") => { mpd::next(); return String::from("ok"); }
                Some("prev") => { mpd::prev(); return String::from("ok"); }
                Some(_) => return String::from("music [now | queue | library | playlists | toggle | next | prev]"),
            };
            music::open(page);
            String::from("ok")
        })
        // волна гашения на пробу / the screen-off wave, to try it
        .ipc("wave", |_| {
            wave::try_it();
            String::from(if wave::enabled() { "ok" } else { "off" })
        })
        .ipc("lock", |_| {
            lock::lock();
            String::from("ok")
        })
        .ipc("caffeine", |args| {
            // «не гасить»: без аргумента — переключить, или on / off / минуты / "keep awake": no argument toggles, or on / off / minutes
            match args.first().map(String::as_str) {
                None => idle::toggle_caffeine(),
                Some("on") => idle::set_caffeine(None, true),
                Some("off") => idle::set_caffeine(None, false),
                Some(m) => match m.parse::<u64>() {
                    Ok(m) => idle::set_caffeine(Some(std::time::Duration::from_secs(m * 60)), true),
                    Err(_) => return String::from("caffeine [on | off | <минуты / minutes>]"),
                },
            }
            String::from(if idle::caffeine_on() { "on" } else { "off" })
        })
        .ipc("clipboard", |_| {
            clipboard::toggle();
            String::from("ok")
        })
        // клавиши громкости и яркости (OSD покажется сам) / volume and brightness keys (the OSD shows by itself)
        .ipc("osd", |args| {
            use amane::{Audio, Brightness, Service};
            match args.first().map(String::as_str) {
                Some("volume_up") | Some("volume_down") => {
                    let up = args[0] == "volume_up";
                    let v = Audio::read().volume() as i32;
                    if Audio::read().muted() {
                        Audio::toggle_mute();
                    }
                    Audio::set_volume((v + if up { 5 } else { -5 }).clamp(0, 100) as u8);
                }
                Some("mute") => Audio::toggle_mute(),
                Some("mic") => {
                    let name = sound::Sound::read().default_source.clone();
                    if !name.is_empty() {
                        sound::toggle_source_mute(&name);
                    }
                }
                Some("brightness_up") | Some("brightness_down") => {
                    let up = args[0] == "brightness_up";
                    let b = Brightness::read().percent() as i32;
                    Brightness::set((b + if up { 5 } else { -5 }).clamp(1, 100) as u8);
                }
                _ => return String::from("osd [volume_up | volume_down | mute | mic | brightness_up | brightness_down]"),
            }
            String::from("ok")
        })
        // страницы: соседняя по кругу (prev/next) или без перехода через пустые (prevPage/nextPage — так же)
        // pages: the neighbouring one round (prev/next; prevPage/nextPage do the same)
        .ipc("pages", |args| {
            let dir = match args.first().map(String::as_str) {
                Some("prev") | Some("prevPage") => -1,
                Some("next") | Some("nextPage") => 1,
                _ => return String::from("pages [prev | next]"),
            };
            mango::step_tag(dir);
            String::from("ok")
        })
        .ipc("wallpaper", |_| {
            picker::toggle();
            String::from("ok")
        })
        .ipc("polkit-test", |_| {
            polkit::test();
            String::from("ok")
        })
        .ipc("monitor", |_| {
            sysmon::toggle();
            String::from("ok")
        })
        .ipc("layout", |_| {
            mango::next_layout();
            String::from("ok")
        })
        // замер на N минут (10): процессор, память, видеокарта, батарея, кадры — отчёт в ~/prismshell-perf-*.txt; ещё раз — стоп
        // a profile for N minutes (10): processor, memory, GPU, battery, frames; report in ~/prismshell-perf-*.txt; again stops it
        .ipc("perf", |args| perf::toggle(args.first().and_then(|a| a.parse().ok()).unwrap_or(10)))
        // звук системы: notify | plug | unplug | shot (для скриптов) / a system sound: notify | plug | unplug | shot (for scripts)
        .ipc("sound", |args| {
            sounds::play(args.first().map(String::as_str).unwrap_or(""));
            String::from("ok")
        })
        // скриншот: full | area / a screenshot: full | area
        .ipc("shot", |args| {
            // «shot edit <файл>» — открыть снимок в редакторе (shotedit.rs) / "shot edit <file>" opens a shot in the editor
            if args.first().map(String::as_str) == Some("edit") {
                if let Some(f) = args.get(1) {
                    shotedit::open(f);
                    return String::from("ok");
                }
                return String::from("shot edit <file>");
            }
            let mode = args.first().cloned().unwrap_or_else(|| String::from("full"));
            // область — своим выбором (region.rs), без slurp / an area through our own picker (region.rs), without slurp
            if mode == "area" {
                region::pick(region::Purpose::Shot);
                return String::from("ok");
            }
            // «shot geom "x,y wxh"» — готовая область (её выбирает mango: super+shift+ЛКМ)
            // "shot geom "x,y wxh"" — a ready area (mango picks it: super+shift+LMB)
            if mode == "geom" {
                let Some(g) = args.get(1) else { return String::from("shot geom \"x,y wxh\"") };
                sys::spawn(&["sh", &sys::script("screenshot.sh"), "geom", g]);
                return String::from("ok");
            }
            sys::spawn(&["sh", &sys::script("screenshot.sh"), &mode]);
            String::from("ok")
        })
        // запись экрана: full | area [none | system | mic | both]; повторный вызов — стоп
        // screen recording: full | area [none | system | mic | both]; calling again stops it
        .ipc("record", |args| {
            let mode = args.first().cloned().unwrap_or_else(|| String::from("full"));
            record(&mode, args.get(1).cloned());
            String::from("ok")
        })
        // меню окна в фокусе — у самого окна (Super+Alt+Space) / the focused window's menu, at the window (Super+Alt+Space)
        .ipc("window", |_| {
            objects::window_menu();
            String::from("ok")
        })
        // подписи под значками приложений — вкл/выкл (неко: «как переключение языка») / names under app icons on/off (neko:
        // "like switching the language")
        .ipc("labels", |_| {
            let on = <theme::Theme as amane::Service>::read().b("appLabels", true);
            theme::set_setting("appLabels", serde_json::json!(!on));
            crate::toast::show(if on { "eye_off" } else { "eye" }, if on { crate::l10n::t("подписи спрятаны") } else { crate::l10n::t("подписи на месте") },
                std::time::Duration::from_millis(1400));
            String::from("ok")
        })
        .ipc("lang", |_| {
            let en = <theme::Theme as amane::Service>::read().lang == "en";
            theme::set_setting("lang", serde_json::json!(if en { "ru" } else { "en" }));
            String::from("ok")
        })
        .ipc("logout", |_| {
            powermenu::run(powermenu::Act::Logout);
            String::from("ok")
        })
        // перезапуск: отдельная сессия переживёт нас / restart: a separate session outlives us
        .ipc("restart", |_| {
            guard::restart();
            String::from("ok")
        })
        // сторож спрашивает, жив ли шелл / the guard asks whether the shell is alive
        .ipc("ping", |_| String::from("pong"))
        // правка виджетов рабочего стола / editing the desktop widgets
        .ipc("widgets", |_| {
            desk::toggle_edit();
            String::from("ok")
        })
        // VPN: без аргумента — переключить; on / off / ping [группа] / update [группа] — обновить подписку / status
        // the VPN: no argument toggles; on / off / ping [group] / update [group] refreshes the subscription / status
        .ipc("vpn", |args| {
            match args.first().map(String::as_str) {
                None | Some("toggle") => vpn::toggle(),
                Some("on") => vpn::connect(),
                Some("off") => vpn::disconnect(),
                Some("ping") => {
                    use amane::Service;
                    let gid = args.get(1).cloned().unwrap_or_else(|| vpn::Vpn::read().st.get("selGroup").and_then(|v| v.as_str()).unwrap_or("").to_string());
                    vpn::ping(&gid);
                }
                Some("update") => {
                    use amane::Service;
                    let gid = args.get(1).cloned().unwrap_or_else(|| vpn::Vpn::read().st.get("selGroup").and_then(|v| v.as_str()).unwrap_or("").to_string());
                    vpn::update_sub(&gid);
                }
                Some("status") => {}
                Some(_) => return String::from("vpn [toggle | on | off | ping [группа / group] | update [группа / group] | status]"),
            }
            vpn::describe()
        })
        .ipc("calc", |_| {
            calcapp::toggle();
            String::from("ok")
        })
        .ipc("soon", |args| {
            let what = args.first().cloned().unwrap_or_default();
            // калькулятор переехал (15.12) / the calculator has moved over (15 Dec)
            if what == "calc" {
                calcapp::toggle();
                return String::from("ok");
            }
            // уже переехавшее (сочетания, переведённые раньше на «soon …») / already moved over (shortcuts migrated earlier to "soon …")
            if what == "edit" {
                desk::toggle_edit();
                return String::from("ok");
            }
            toast::show("info", l10n::vs(format!("{}{what}", l10n::t("ещё не переехало: ")), format!("{}{what}{}", l10n::t("ещё не переехало: "), l10n::t(". оно в пути."))),
                std::time::Duration::from_millis(2000));
            String::from("ok")
        })
        .run();
    // шелл закрывается — гасим ядро VPN, чтобы не висел туннель / the shell is closing: stop the VPN core so no tunnel is
    // left hanging
    vpn::shutdown();
    // и эквалайзер: звук обратно на настоящее устройство / and the equaliser: the sound back onto the real device
    eq::shutdown();
    // выходить сразу, не давая обработчикам выхода гасить то, чем ещё пользуются другие потоки (patch 59, amane/src/exit.rs)
    // leave at once, so the exit handlers don't tear down what other threads still use (patch 59, amane/src/exit.rs)
    // связь с композитором оборвалась сама — код 71, и сторож поднимет шелл снова (если сам композитор жив)
    // the link to the compositor broke by itself: code 71, so the guard brings the shell back up (if the compositor is alive)
    amane::exit_now(if amane::connection_broke() { guard::CONNECTION_LOST } else { 0 });
}

// клиент: отправить команду в сокет запущенного шелла и напечатать ответ
// the client: send a command to the running shell's socket and print the reply
// окружение сеанса — в systemd и D-Bus (порталы, программы из меню): шелл делает это сам, раз в сеанс. Раньше это была длинная
// строка exec_once в конфиге mango, а mango не читает строки длиннее 255 символов (неко, 15.12) — её можно просто удалить
// the session's environment into systemd and D-Bus (portals, apps from the menu): the shell does it itself, once a session. It
// used to be a long exec_once line in the mango config, and mango doesn't read lines over 255 characters (neko, 15 Dec): that
// line can simply go
fn session_env() {
    let dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
    if dir.is_empty() {
        return;
    }
    let mark = std::path::Path::new(&dir).join("prismshell-env-done");
    if mark.exists() {
        return;
    }
    sys::bg(move || {
        let vars = "WAYLAND_DISPLAY XDG_CURRENT_DESKTOP QT_QPA_PLATFORMTHEME PLASMA_INTEGRATION_USE_PORTAL";
        let cmd = format!("dbus-update-activation-environment --systemd {vars} 2>/dev/null || dbus-update-activation-environment {vars}");
        if sys::run(&["sh", "-c", &cmd]).ok {
            let _ = std::fs::write(&mark, "");
        }
    });
}

fn ipc_client(args: &[String]) -> i32 {
    let Some(name) = args.first() else {
        eprintln!("prismshell ipc <launcher|clipboard> [args…]");
        return 2;
    };
    // шелла нет — запустить и подождать (сочетания не умирают вместе с ним) / no shell: start it and wait (shortcuts don't die with it)
    let mut stream = match guard::connect_or_start() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("prismshell не запущен ({e}) / prismshell isn't running ({e})");
            /*
             * закрыть/завершить: сочетание — «prismshell ipc close || mmsg dispatch killclient». Если шелл жив, но не успел
             * ответить (занят), запасной путь закрывал окно сразу, без «нажми ещё раз» — так было в полноэкранных играх (неко,
             * 14.12). Запасной путь — только когда шелла правда нет
             * close/kill: the shortcut is "prismshell ipc close || mmsg dispatch killclient". When the shell is alive but too
             * busy to answer, the fallback closed the window at once, without "press again": that's what happened in
             * full-screen games (neko, 14 Dec). The fallback is only for when there's really no shell
             */
            // (сам этот вызов — тоже «prismshell»: его не считаем / this very call is "prismshell" too: it doesn't count)
            let me = std::process::id().to_string();
            let alive = sys::run(&["pgrep", "-x", "prismshell"]).out.lines().any(|p| p.trim() != me);
            if matches!(name.as_str(), "close" | "kill") && alive {
                return 0;
            }
            return 1;
        }
    };
    let call = IpcCall::new(name, &args[1..]);
    if call.write(&mut stream).is_err() || stream.shutdown(Shutdown::Write).is_err() {
        return 1;
    }
    let mut reply = String::new();
    let _ = stream.read_to_string(&mut reply);
    let _ = std::io::stdout().write_all(reply.as_bytes());
    if !reply.ends_with('\n') && !reply.is_empty() {
        println!();
    }
    0
}

// запись экрана: full | area | geom:X,Y WxH (окно); звук — none | system | mic | both, без него — из настроек; повторный вызов —
// стоп. Общая для сочетания и меню окна
// screen recording: full | area | geom:X,Y WxH (a window); sound none | system | mic | both, from the settings when not given;
// calling again stops it. Shared by the shortcut and the window menu
pub fn record(mode: &str, audio: Option<String>) {
    let th = <theme::Theme as amane::Service>::read();
    let audio = audio.unwrap_or_else(|| { let a = th.s("recAudio"); if a.is_empty() { String::from("system") } else { a } });
    let n = |k: &str| (th.n(k, 0.0) as i64).to_string();
    let (fps, height, kbps) = (n("recFps"), n("recHeight"), n("recBitrate"));
    let encoder = if th.b("recCpu", false) { "cpu" } else { "auto" };
    drop(th);
    let was = sys::run(&["pgrep", "-x", "wf-recorder"]).ok;
    // область — сначала выбрать её (region.rs); идущая запись останавливается как обычно
    // an area: pick it first (region.rs); a running recording stops as usual
    if mode == "area" && !was {
        region::pick(region::Purpose::Record(Some(audio)));
        return;
    }
    if was {
        sys::spawn(&["sh", &sys::script("record.sh"), mode, &audio, &fps, &height, &kbps, encoder]);
        toast::show("videocam", l10n::t("запись остановлена"), std::time::Duration::from_millis(2200));
        return;
    }
    /*
     * подсказка — до записи, а не в ней: всплывашка сверху попадала в начало каждого видео (неко, 14.12). Запись начинается,
     * когда она уже ушла
     * the hint goes before the recording, not into it: the popup at the top got into the start of every video (neko, 14 Dec).
     * The recording starts once it has gone
     */
    toast::show("videocam", l10n::t("запись начнётся через секунду — повтори сочетание, чтобы остановить"), std::time::Duration::from_millis(900));
    let (mode, audio) = (mode.to_string(), audio);
    sys::bg(move || {
        std::thread::sleep(std::time::Duration::from_millis(1400));
        sys::spawn(&["sh", &sys::script("record.sh"), &mode, &audio, &fps, &height, &kbps, encoder]);
    });
}
