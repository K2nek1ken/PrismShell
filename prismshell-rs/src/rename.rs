// переезд с имени nyashell на PrismShell: папки, ярлыки, старые ссылки
// the move from the nyashell name to PrismShell: folders, launcher entries, the old links
//
// При первом запуске под новым именем каждая старая папка переезжает на новое место целиком (rename — мгновенно, без
// копирования), а на старом месте остаётся символическая ссылка на новое. Так продолжают работать все, кто знает старый путь:
// старые бинды mango (`~/.local/share/nyashell/scripts/…`), include в kitty.conf, приглашение fish, qt6ct, свои скрипты неко.
// Шелл сам переписывает то, что пишет он (конфиг mango, kitty, fish, qt6ct), так что со временем ссылки становятся не нужны,
// но удалять их — дело неко. Если обе папки уже есть настоящими (шелл запускали и так, и так) — ничего не трогаем.
// On the first start under the new name each old folder moves to its new place whole (rename: instant, no copying), and the
// old place keeps a symbolic link to the new one. So everyone who knows the old path keeps working: old mango binds
// (`~/.local/share/nyashell/scripts/…`), the include in kitty.conf, the fish prompt, qt6ct, neko's own scripts. The shell rewrites
// what it writes itself (the mango config, kitty, fish, qt6ct), so the links stop being needed over time, but removing them is
// neko's call. If both folders already exist for real (the shell was started both ways), nothing is touched.

use std::path::{Path, PathBuf};

pub const OLD: &str = "nyashell";
pub const NEW: &str = "prismshell";

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from).unwrap_or_else(|| home().join(fallback))
}

// пары «старое → новое»; порядок не важен / "old → new" pairs; the order doesn't matter
// одни места шелла смотрят на XDG_*_HOME, другие — прямо в ~/.config и т. п.; если они расходятся, переносим оба варианта
// some of the shell's places follow XDG_*_HOME, others go straight to ~/.config and so on; if they differ, both get moved
fn pairs() -> Vec<(PathBuf, PathBuf)> {
    let mut out: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (var, fallback) in [("XDG_CONFIG_HOME", ".config"), ("XDG_STATE_HOME", ".local/state"), ("XDG_DATA_HOME", ".local/share"),
                            ("XDG_CACHE_HOME", ".cache")] {
        for base in [xdg(var, fallback), home().join(fallback)] {
            let mut add = |old: PathBuf, new: PathBuf| {
                if !out.iter().any(|(o, _)| *o == old) {
                    out.push((old, new));
                }
            };
            add(base.join(OLD), base.join(NEW));
            if var == "XDG_CONFIG_HOME" {
                add(base.join(format!("{OLD}-vpn")), base.join(format!("{NEW}-vpn")));
            }
            if var == "XDG_DATA_HOME" {
                add(base.join("fonts").join(OLD), base.join("fonts").join(NEW));
            }
        }
    }
    out
}

// что делать с одной парой / what to do with one pair
#[derive(Debug, PartialEq)]
enum Step {
    // нечего переносить / nothing to move
    Nothing,
    // перенести и оставить ссылку / move it and leave a link
    Move,
    // новая уже есть, старая — тоже настоящая: не трогаем / the new one exists and so does a real old one: hands off
    Both,
}

fn step(old: &Path, new: &Path) -> Step {
    let old_real = old.symlink_metadata().is_ok_and(|m| !m.file_type().is_symlink());
    if !old_real {
        return Step::Nothing;
    }
    if new.symlink_metadata().is_ok() { Step::Both } else { Step::Move }
}

fn move_one(old: &Path, new: &Path) -> std::io::Result<()> {
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::rename(old, new)?;
    // ссылка относительная, если обе в одной папке (переживёт смену $HOME) / a relative link when both share a folder
    let target = if old.parent() == new.parent() { PathBuf::from(new.file_name().unwrap_or_default()) } else { new.to_path_buf() };
    std::os::unix::fs::symlink(target, old)
}

// вызывается в самом начале main — и сторожем, и шеллом; повторный вызов ничего не делает
// called at the very start of main, by both the guard and the shell; calling it again does nothing
pub fn migrate() {
    for (old, new) in pairs() {
        match step(&old, &new) {
            Step::Nothing => {}
            Step::Both => eprintln!("prismshell: есть и {}, и {} — оставляю обе как есть / both exist, leaving them be",
                old.display(), new.display()),
            Step::Move => match move_one(&old, &new) {
                Ok(()) => eprintln!("prismshell: {} → {} (на старом месте — ссылка / a link stays at the old place)",
                    old.display(), new.display()),
                Err(e) => eprintln!("prismshell: не вышло перенести {} → {}: {e} / couldn't move it", old.display(), new.display()),
            },
        }
    }
    drop_old_launchers();
    rename_app_ids();
}

// избранное, закреплённое на панели и счётчик запусков хранят id ярлыков: «nyashell-wifi» → «prismshell-wifi»
// favourites, bar pins and launch counts keep launcher ids: "nyashell-wifi" → "prismshell-wifi"
fn rename_app_ids() {
    let dir = xdg("XDG_CONFIG_HOME", ".config").join(NEW);
    for name in ["favorites.json", "favorites-layout.json", "pinned.json", "usage.json"] {
        let f = dir.join(name);
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let old = format!("\"{OLD}-");
        if text.contains(&old) {
            let _ = std::fs::write(&f, text.replace(&old, &format!("\"{NEW}-")));
        }
    }
}

// ярлыки менеджеров со старым app_id (nyashell-wifi.desktop…) — build.sh ставит новые / the managers' launcher entries with the
// old app_id: build.sh installs new ones
fn drop_old_launchers() {
    let apps = xdg("XDG_DATA_HOME", ".local/share").join("applications");
    let Ok(dir) = std::fs::read_dir(&apps) else { return };
    for e in dir.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with(&format!("{OLD}-")) && name.ends_with(".desktop") && apps.join(name.replacen(OLD, NEW, 1)).exists() {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

// переменная окружения по новому имени, а если её нет — по старому (PRISM_MEM_LIMIT_MB, раньше NYASH_MEM_LIMIT_MB)
// an environment variable by the new name, or by the old one if it's missing (PRISM_MEM_LIMIT_MB, formerly NYASH_MEM_LIMIT_MB)
pub fn env(name: &str) -> Option<String> {
    std::env::var(name).ok().or_else(|| name.strip_prefix("PRISM_").and_then(|rest| std::env::var(format!("NYASH_{rest}")).ok()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("prism-rename-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap_or_default();
        d
    }

    #[test]
    fn an_old_folder_moves_and_leaves_a_link() {
        let d = scratch("move");
        let (old, new) = (d.join(OLD), d.join(NEW));
        std::fs::create_dir_all(&old).unwrap_or_default();
        std::fs::write(old.join("settings.json"), "{}").unwrap_or_default();
        assert_eq!(step(&old, &new), Step::Move);
        move_one(&old, &new).unwrap_or_default();
        assert!(new.join("settings.json").is_file());
        assert!(old.symlink_metadata().is_ok_and(|m| m.file_type().is_symlink()));
        // через старый путь всё ещё видно / still visible through the old path
        assert!(old.join("settings.json").is_file());
        // второй раз — нечего делать / the second time there's nothing to do
        assert_eq!(step(&old, &new), Step::Nothing);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn two_real_folders_are_left_alone() {
        let d = scratch("both");
        let (old, new) = (d.join(OLD), d.join(NEW));
        std::fs::create_dir_all(&old).unwrap_or_default();
        std::fs::create_dir_all(&new).unwrap_or_default();
        assert_eq!(step(&old, &new), Step::Both);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn nothing_old_nothing_to_do() {
        let d = scratch("none");
        assert_eq!(step(&d.join(OLD), &d.join(NEW)), Step::Nothing);
        let _ = std::fs::remove_dir_all(&d);
    }
}
