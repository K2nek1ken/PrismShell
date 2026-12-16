// съёмные носители (неко, 15.11: сверка с KDE — «что делать при подключении флешки, автомонтирование»). Шелл раз в 2 с
// смотрит lsblk: появился раздел на подключаемом устройстве — уведомление с «Открыть» и «Извлечь» (или сразу подключить, если
// так выбрано). Подключает и извлекает udisks (udisksctl) — без пароля, как в любом рабочем столе
// removable storage (neko, 15 Nov: compared with KDE, "what to do when a flash drive is plugged in, automounting"). Every 2 s
// the shell looks at lsblk: a partition appearing on a hotplug device gets a notification with "Open" and "Eject" (or is mounted
// at once, if chosen). udisks (udisksctl) mounts and ejects, no password, as on any desktop

use std::collections::HashSet;
use std::time::Duration;

use serde_json::Value;

use crate::l10n::t;
use crate::sys;

#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub path: String,
    pub disk: String,
    pub label: String,
    pub size: String,
    pub mount: String,
}

// разделы с файловой системой на подключаемых устройствах / partitions with a filesystem on hotplug devices
pub fn parse(json: &str) -> Vec<Part> {
    let Ok(v) = serde_json::from_str::<Value>(json) else { return Vec::new() };
    let mut out = Vec::new();
    fn walk(n: &Value, disk: &str, hot: bool, out: &mut Vec<Part>) {
        let s = |k: &str| n[k].as_str().unwrap_or("").to_string();
        let flag = |k: &str| n[k].as_bool().unwrap_or(false) || n[k].as_str() == Some("1");
        let hot = hot || flag("hotplug") || flag("rm");
        let path = s("path");
        let disk = if n["type"].as_str() == Some("disk") { path.clone() } else { disk.to_string() };
        if hot && !s("fstype").is_empty() && s("fstype") != "swap" && n["type"].as_str() != Some("loop") {
            out.push(Part { path: path.clone(), disk: disk.clone(), label: s("label"), size: s("size"), mount: s("mountpoint") });
        }
        if let Some(kids) = n["children"].as_array() {
            for k in kids {
                walk(k, &disk, hot, out);
            }
        }
    }
    for d in v["blockdevices"].as_array().into_iter().flatten() {
        walk(d, "", false, &mut out);
    }
    out
}

fn list() -> Vec<Part> {
    let o = sys::run(&["lsblk", "-J", "-o", "NAME,PATH,TYPE,RM,HOTPLUG,FSTYPE,LABEL,SIZE,MOUNTPOINT"]);
    if o.ok { parse(&o.out) } else { Vec::new() }
}

fn mount(p: &Part) -> Option<String> {
    if !p.mount.is_empty() {
        return Some(p.mount.clone());
    }
    let o = sys::run(&["udisksctl", "mount", "--no-user-interaction", "-b", &p.path]);
    // «Mounted /dev/sdb1 at /run/media/neko/STICK» / "Mounted /dev/sdb1 at /run/media/neko/STICK"
    o.out.split(" at ").nth(1).map(|s| s.trim().trim_end_matches('.').to_string()).filter(|_| o.ok)
}

pub fn eject(p: &Part) {
    sys::run(&["udisksctl", "unmount", "--no-user-interaction", "-b", &p.path]);
    if !p.disk.is_empty() {
        sys::run(&["udisksctl", "power-off", "--no-user-interaction", "-b", &p.disk]);
    }
}

fn announce(p: Part) {
    std::thread::spawn(move || {
        let name = if p.label.is_empty() { p.path.clone() } else { p.label.clone() };
        let auto = crate::theme::setting_bool("automount", false);
        let at = if auto { mount(&p) } else { None };
        let body = match &at {
            Some(dir) => format!("{} · {dir}", p.size),
            None => p.size.clone(),
        };
        let act = sys::run(&["notify-send", "-a", "PrismShell", "-i", "drive-removable-media",
            "-A", &format!("open={}", t("Открыть")), "-A", &format!("eject={}", t("Извлечь")),
            &format!("{}: {name}", t("Подключён носитель")), &body]).out;
        match act.trim() {
            "open" => {
                if let Some(dir) = at.or_else(|| mount(&p)) {
                    sys::spawn(&["xdg-open", &dir]);
                } else {
                    crate::toast::show("hdd", t("не вышло подключить носитель"), Duration::from_secs(3));
                }
            }
            "eject" => {
                eject(&p);
                crate::toast::show("hdd", t("можно вынимать"), Duration::from_secs(3));
            }
            _ => {}
        }
    });
}

pub fn start() {
    std::thread::spawn(|| {
        // что было при запуске — не объявляем / what was there at start isn't announced
        let mut known: HashSet<String> = list().into_iter().map(|p| p.path).collect();
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = list();
            let paths: HashSet<String> = now.iter().map(|p| p.path.clone()).collect();
            if crate::theme::setting_bool("removableNotify", true) {
                let added: Vec<Part> = now.iter().filter(|p| !known.contains(&p.path)).cloned().collect();
                if known.iter().any(|k| !paths.contains(k)) {
                    crate::sounds::play("unplug");
                }
                if !added.is_empty() {
                    crate::sounds::play("plug");
                }
                for p in added {
                    announce(p);
                }
            }
            known = paths;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hotplug_partitions() {
        let j = r#"{"blockdevices":[
            {"name":"nvme0n1","path":"/dev/nvme0n1","type":"disk","rm":false,"hotplug":false,"fstype":null,"label":null,"size":"256G","mountpoint":null,
             "children":[{"name":"nvme0n1p2","path":"/dev/nvme0n1p2","type":"part","rm":false,"hotplug":false,"fstype":"ext4","label":null,"size":"255G","mountpoint":"/"}]},
            {"name":"sdb","path":"/dev/sdb","type":"disk","rm":true,"hotplug":true,"fstype":null,"label":null,"size":"29G","mountpoint":null,
             "children":[{"name":"sdb1","path":"/dev/sdb1","type":"part","rm":true,"hotplug":true,"fstype":"vfat","label":"STICK","size":"29G","mountpoint":null}]}]}"#;
        let p = parse(j);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0], Part { path: "/dev/sdb1".into(), disk: "/dev/sdb".into(), label: "STICK".into(), size: "29G".into(), mount: String::new() });
    }
}
