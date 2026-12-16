// питание — как Power.qml в старом шелле: батарея (процент, заряд, сколько осталось), профили питания
// (power-profiles-daemon или TLP), предупреждение о разряде и сон при критическом заряде
// power, like Power.qml in the old shell: the battery (percent, charging, time left), power profiles
// (power-profiles-daemon or TLP), a low-battery warning and sleep at the critical level

use std::time::{Duration, Instant};

use amane::{Battery, Service};

use crate::l10n::t;
use crate::sys::{self, bg};

pub struct Power {
    pub profile: String,
    pub profiles: Vec<String>,
    pub backend: String, // ppd | tlp | none
    // секунд до разряда / до полной (из upower) / seconds to empty / to full (from upower)
    pub to_empty: u64,
    pub to_full: u64,
    // подробности батареи из /sys (для менеджера питания) / battery details from /sys (for the power manager)
    pub details: Details,
    next: Instant,
    ready_at: Instant,
    warned: bool,
    slept: bool,
    // заголовки отправленных предупреждений — снять их, когда зарядка подключена / the titles of the warnings sent: to take
    // them down once the charger is in
    sent: Vec<String>,
}

impl Service for Power {
    fn new() -> Self {
        let now = Instant::now();
        Power {
            profile: String::new(),
            profiles: Vec::new(),
            backend: String::from("none"),
            to_empty: 0,
            to_full: 0,
            details: Details::default(),
            next: now,
            ready_at: now + Duration::from_secs(6),
            warned: false,
            slept: false,
            sent: Vec::new(),
        }
    }

    fn interval() -> Duration {
        Duration::from_secs(2)
    }

    fn update(&mut self) -> bool {
        let now = Instant::now();
        if now >= self.next {
            self.next = now + Duration::from_secs(15);
            static BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
            sys::bg_once(&BUSY, load);
        }
        // разряд: предупредить на «низком», уснуть на «критическом» (пороги — из настроек старого шелла)
        // discharging: warn at "low", sleep at "critical" (the thresholds come from the old shell's settings)
        if now >= self.ready_at {
            let (present, pct, charging) = {
                let b = Battery::read();
                (b.present(), b.percent(), b.charging())
            };
            let on_battery = present && !charging;
            // prismshell: предел кадров для всех окон шелла, свой от сети и от батареи (Аманэ, патч 54). Анимации идут по часам,
            // так что на батарее они просто делают меньше шагов. 0 — как у экрана
            // a frame cap for every shell window, one on mains and one on battery (Amane, patch 54). Animations run by the clock,
            // so on battery they just take fewer steps. 0: the screen's own rate
            let cap = if on_battery { crate::theme::setting_num("fpsBattery", 40.0) } else { crate::theme::setting_num("fpsAc", 0.0) };
            let cap = if cap >= 1.0 { cap.clamp(10.0, 240.0) as u32 } else { 0 };
            if amane::max_fps() != cap {
                amane::set_max_fps(cap);
            }
            if !on_battery {
                self.warned = false;
                self.slept = false;
                // зарядку подключили — предупреждения о разряде больше не нужны (неко, 11.12) / the charger is in: the
                // low-battery warnings aren't needed any more (neko, 11 Dec)
                if !self.sent.is_empty() {
                    let sent = std::mem::take(&mut self.sent);
                    let ids: Vec<u32> = amane::Notifications::read().list().iter()
                        .filter(|n| n.app_name() == "PrismShell" && sent.iter().any(|s| s == n.summary()))
                        .map(|n| n.id()).collect();
                    for id in ids {
                        amane::Notifications::dismiss(id);
                    }
                }
            } else {
                let (low, crit) = crate::theme::battery_thresholds();
                if !self.warned && pct <= low {
                    self.warned = true;
                    let (title, body) = if crate::l10n::voice() {
                        (format!("{}{pct}%.", t("заряд ")), t("неужели розетка настолько далеко?").to_string())
                    } else {
                        (t("Батарея садится").to_string(), format!("{pct}% — {}", t("подключи зарядку")))
                    };
                    self.sent.push(title.clone());
                    sys::spawn(&["notify-send", "-u", "critical", "-a", "PrismShell", "-h", "string:x-canonical-private-synchronous:battery", &title, &body]);
                }
                if !self.slept && crit > 0 && pct <= crit {
                    self.slept = true;
                    // перед сном — сказать, почему экран сейчас погаснет / before sleeping, say why the screen is about to go dark
                    let (title, body) = if crate::l10n::voice() {
                        (format!("{}{pct}%{}", t("заряд "), t(". засыпаю.")), t("скажи моей жене, что я люблю её.").to_string())
                    } else {
                        (t("Батарея почти села").to_string(), format!("{pct}% — {}", t("засыпаю, чтобы не потерять работу")))
                    };
                    self.sent.push(title.clone());
                    sys::spawn(&["notify-send", "-u", "critical", "-a", "PrismShell", "-h", "string:x-canonical-private-synchronous:battery", &title, &body]);
                    bg(|| {
                        sys::sh("systemctl suspend 2>/dev/null || loginctl suspend", &[]);
                    });
                }
            }
        }
        false
    }
}

fn load() {
    let o = sys::sh(
        "if powerprofilesctl get >/dev/null 2>&1; then echo ppd; powerprofilesctl get; echo ==; \
           powerprofilesctl list 2>/dev/null | grep -oE '(power-saver|balanced|performance):'; \
         elif command -v tlp >/dev/null; then echo tlp; tlp-stat -s 2>/dev/null | grep -i 'power source\\|mode' | head -2; fi; \
         echo ===; b=$(upower -e 2>/dev/null | grep -m1 BAT); [ -n \"$b\" ] && upower -i \"$b\" | grep -E 'time to (empty|full)'",
        &[],
    );
    let (prof, up) = o.out.split_once("===").unwrap_or((&o.out, ""));
    let mut lines = prof.lines();
    let kind = lines.next().unwrap_or("").trim().to_string();
    let rest: Vec<&str> = lines.collect();
    let (profile, profiles) = match kind.as_str() {
        "ppd" => {
            let joined = rest.join("\n");
            let (cur, list) = joined.split_once("==").unwrap_or((&joined, ""));
            (cur.trim().to_string(),
             list.lines().map(|x| x.trim().trim_end_matches(':').to_string()).filter(|x| !x.is_empty()).collect())
        }
        "tlp" => {
            let txt = rest.join(" ").to_lowercase();
            let p = if txt.contains("battery") || txt.contains("bat ") { "power-saver" } else { "performance" };
            (p.to_string(), vec!["power-saver".to_string(), "performance".to_string()])
        }
        _ => (String::new(), Vec::new()),
    };
    // «time to empty: 3,2 hours» / «45.0 minutes»
    let secs = |what: &str| -> u64 {
        up.lines().find(|l| l.contains(what)).and_then(|l| {
            let v = l.split(':').nth(1)?.trim().replace(',', ".");
            let mut it = v.split_whitespace();
            let n: f64 = it.next()?.parse().ok()?;
            let unit = it.next().unwrap_or("");
            Some(if unit.starts_with("hour") { n * 3600.0 } else if unit.starts_with("min") { n * 60.0 } else { n } as u64)
        }).unwrap_or(0)
    };
    let mut p = Power::write();
    p.backend = if kind.is_empty() { String::from("none") } else { kind };
    p.profile = profile;
    p.profiles = profiles;
    p.to_empty = secs("time to empty");
    p.to_full = secs("time to full");
    p.details = read_details();
}

// ─── подробности батареи / battery details ───
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Details {
    pub watts: f32,           // сколько сейчас тянет или заряжается, Вт / the current draw or charge rate, W
    pub health: Option<f32>,  // ёмкость от заводской, 0…1 / capacity versus design, 0…1
    pub cycles: Option<u32>,
    pub limit: Option<u8>,    // порог заряда, % / the charge limit, %
    pub model: String,
    pub tech: String,
}

fn read_details() -> Details {
    let Some(dir) = std::fs::read_dir("/sys/class/power_supply").ok().and_then(|d| {
        d.flatten().map(|e| e.path()).find(|p| std::fs::read_to_string(p.join("type")).map(|t| t.trim() == "Battery").unwrap_or(false))
    }) else { return Details::default() };
    let num = |name: &str| -> Option<f64> { std::fs::read_to_string(dir.join(name)).ok()?.trim().parse().ok() };
    let txt = |name: &str| std::fs::read_to_string(dir.join(name)).map(|s| s.trim().to_string()).unwrap_or_default();
    // мощность: power_now (мкВт) или ток × напряжение / power: power_now (µW) or current × voltage
    let watts = num("power_now").map(|p| p / 1e6)
        .or_else(|| Some(num("current_now")? * num("voltage_now")? / 1e12)).unwrap_or(0.0) as f32;
    let health = num("energy_full").zip(num("energy_full_design"))
        .or_else(|| num("charge_full").zip(num("charge_full_design")))
        .filter(|(_, d)| *d > 0.0).map(|(f, d)| (f / d) as f32);
    Details {
        watts,
        health,
        cycles: num("cycle_count").map(|c| c as u32).filter(|c| *c > 0),
        limit: num("charge_control_end_threshold").map(|v| v as u8).filter(|v| *v < 100),
        model: txt("model_name"),
        tech: txt("technology"),
    }
}

// батарея сейчас: (есть, заряд, заряжается, полная). Для показа без батареи (скриншоты, песочница) —
// PRISM_DEMO_BATTERY="34", "100", "12" или "56c" (c — заряжается)
// the battery now: (present, charge, charging, full). For showing without a battery (screenshots, a sandbox):
// PRISM_DEMO_BATTERY="34", "100", "12" or "56c" (c: charging)
pub fn battery_now() -> (bool, u8, bool, bool) {
    if let Some((pct, charging)) = std::env::var("PRISM_DEMO_BATTERY").ok().and_then(|s| {
        let charging = s.ends_with('c');
        s.trim_end_matches('c').parse::<u8>().ok().map(|p| (p.min(100), charging))
    }) {
        return (true, pct, charging, pct >= 100);
    }
    let b = Battery::read();
    (b.present(), b.percent(), b.charging(), b.full())
}

pub fn set_profile(name: &str) {
    let backend = {
        let mut p = Power::write();
        p.profile = name.to_string();
        p.backend.clone()
    };
    let name = name.to_string();
    bg(move || {
        if backend == "tlp" {
            sys::run(&["pkexec", "tlp", if name == "power-saver" { "bat" } else { "ac" }]);
        } else {
            sys::run(&["powerprofilesctl", "set", &name]);
        }
        load();
    });
}

pub fn fmt(sec: u64) -> String {
    if sec == 0 {
        return String::new();
    }
    let h = sec / 3600;
    let m = (sec % 3600 + 30) / 60;
    if h > 0 { format!("{h}{}{m}{}", t(" ч "), t(" мин")) } else { format!("{m}{}", t(" мин")) }
}

// как поставить TLP — командой того пакетного менеджера, что есть в системе (смотрим один раз)
// how to install TLP: a command for whichever package manager the system has (looked up once)
pub fn install_hint() -> String {
    static CMD: std::sync::OnceLock<Option<&'static str>> = std::sync::OnceLock::new();
    let cmd = *CMD.get_or_init(|| {
        let has = |b: &str| ["/usr/bin", "/bin", "/usr/local/bin"].iter().any(|d| std::path::Path::new(d).join(b).exists());
        [("pacman", "sudo pacman -S tlp"), ("apt", "sudo apt install tlp"), ("dnf", "sudo dnf install tlp"), ("zypper", "sudo zypper install tlp"),
         ("xbps-install", "sudo xbps-install tlp"), ("emerge", "sudo emerge tlp")]
            .iter().find(|(b, _)| has(b)).map(|(_, c)| *c)
    });
    match cmd {
        Some(c) => format!("{}\n«{c}»", crate::l10n::t("поставь:")),
        None => crate::l10n::t("поставь TLP — и профили появятся").to_string(),
    }
}

// профили и выбранный; для показа без power-profiles-daemon — PRISM_DEMO_PROFILE="balanced" (три обычных профиля)
// the profiles and the chosen one; for showing without power-profiles-daemon: PRISM_DEMO_PROFILE="balanced" (the usual three)
pub fn profiles_now(p: &Power) -> (Vec<String>, String) {
    match std::env::var("PRISM_DEMO_PROFILE") {
        Ok(cur) => (["power-saver", "balanced", "performance"].iter().map(|s| s.to_string()).collect(), cur),
        Err(_) => (p.profiles.clone(), p.profile.clone()),
    }
}

// полное название профиля — для «Питания» по макету неко / a profile's full name, for "Power" after neko's mock-up
pub fn profile_title(p: &str) -> String {
    match p {
        "power-saver" => t("Энергосбережение").to_string(),
        "balanced" => t("Сбалансированный").to_string(),
        "performance" => t("Производительность").to_string(),
        other => other.to_string(),
    }
}

pub fn profile_label(p: &str) -> String {
    match p {
        "power-saver" => t("экономия").to_string(),
        "balanced" => t("баланс").to_string(),
        "performance" => t("мощность").to_string(),
        other => other.to_string(),
    }
}

pub fn state_text(p: &Power, present: bool, charging: bool, full: bool) -> String {
    if !present {
        t("от сети").to_string()
    } else if full {
        t("заряжена").to_string()
    } else if charging {
        let f = fmt(p.to_full);
        if f.is_empty() { t("заряжается").to_string() } else { format!("{}{}{f}", t("заряжается"), t(" · до полной ")) }
    } else {
        let f = fmt(p.to_empty);
        if f.is_empty() { t("от батареи").to_string() } else { format!("{}{}{f}", t("от батареи"), t(" · осталось ")) }
    }
}
