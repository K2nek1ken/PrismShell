// диск и время работы — то, чего нет у сервисов Аманэ (процессор и память — их Cpu и Memory). Раз в 10 с
// the disk and uptime, which Amane's services don't have (CPU and memory are their Cpu and Memory). Every 10 s

use std::time::Duration;

use amane::Service;

use crate::l10n::t;

#[derive(Default)]
pub struct SysInfo {
    pub disk: f32,   // 0…1, корень / the root
    pub uptime: u64, // секунды / seconds
    // видеокарта 0…1: у встроенной Intel без root нагрузку не прочитать — берём текущую частоту от максимальной
    // (как в старом шелле); у AMD — gpu_busy_percent / the GPU 0…1: integrated Intel load can't be read without root, so the
    // current frequency over the maximum (as in the old shell); AMD has gpu_busy_percent
    pub gpu: f32,
    pub temp: f32, // °C, самый горячий датчик / the hottest sensor
    tick: u32,
}

impl Service for SysInfo {
    fn new() -> Self {
        let mut s = SysInfo::default();
        s.update();
        s
    }

    fn interval() -> Duration {
        Duration::from_secs(2)
    }

    fn update(&mut self) -> bool {
        let (gpu, temp) = (read_gpu(), read_temp());
        let quick = (gpu - self.gpu).abs() > 0.005 || (temp - self.temp).abs() > 0.4;
        self.gpu = gpu;
        self.temp = temp;
        self.tick += 1;
        // диск и время работы — раз в 10 с / the disk and uptime every 10 s
        if self.tick % 5 != 1 {
            return quick;
        }
        let uptime = std::fs::read_to_string("/proc/uptime").ok()
            .and_then(|s| s.split_whitespace().next().and_then(|x| x.parse::<f64>().ok())).unwrap_or(0.0) as u64;
        // «df» без оболочки: размер и занято в килобайтах / "df" without a shell: size and used in kilobytes
        let o = crate::sys::run(&["df", "-Pk", "/"]);
        let disk = o.out.lines().nth(1).and_then(|l| {
            let f: Vec<&str> = l.split_whitespace().collect();
            let size: f64 = f.get(1)?.parse().ok()?;
            let used: f64 = f.get(2)?.parse().ok()?;
            Some((used / size.max(1.0)) as f32)
        }).unwrap_or(0.0);
        let changed = (disk - self.disk).abs() > 0.001 || uptime / 60 != self.uptime / 60;
        self.disk = disk;
        self.uptime = uptime;
        changed || quick
    }
}

impl SysInfo {
    pub fn uptime_text(&self) -> String {
        let (d, h, m) = (self.uptime / 86400, self.uptime % 86400 / 3600, self.uptime % 3600 / 60);
        let mut s = String::new();
        if d > 0 {
            s += &format!("{d}{}", t(" д "));
        }
        if h > 0 {
            s += &format!("{h}{}", t(" ч "));
        }
        s + &format!("{m}{}", t(" мин"))
    }
}

fn read_gpu() -> f32 {
    let Ok(rd) = std::fs::read_dir("/sys/class/drm") else { return 0.0 };
    let mut cards: Vec<_> = rd.flatten().map(|e| e.path()).filter(|p| {
        let n = p.file_name().and_then(|x| x.to_str()).unwrap_or("");
        n.starts_with("card") && !n.contains('-')
    }).collect();
    cards.sort();
    let num = |p: std::path::PathBuf| std::fs::read_to_string(p).ok().and_then(|s| s.trim().parse::<f32>().ok());
    for c in cards {
        if let (Some(a), Some(m)) = (num(c.join("gt_act_freq_mhz")), num(c.join("gt_RP0_freq_mhz"))) {
            return if m > 0.0 { (a / m).min(1.0) } else { 0.0 };
        }
        if let Some(b) = num(c.join("device/gpu_busy_percent")) {
            return (b / 100.0).min(1.0);
        }
    }
    0.0
}

fn read_temp() -> f32 {
    let Ok(rd) = std::fs::read_dir("/sys/class/thermal") else { return 0.0 };
    rd.flatten().filter_map(|e| std::fs::read_to_string(e.path().join("temp")).ok())
        .filter_map(|s| s.trim().parse::<f32>().ok()).fold(0.0f32, f32::max) / 1000.0
}
