use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use super::{DesktopAction, DesktopApp, exec, icons};

// the desktop file id: its path inside applications/, with / turned into -
pub fn id(applications: &Path, path: &Path) -> Option<String> {
    if path.extension()? != "desktop" {
        return None;
    }

    let relative = path.strip_prefix(applications).ok()?;

    let id = relative.to_str()?.replace('/', "-");

    Some(id)
}

// none for files that are not programs, or that ask not to be shown in menus
pub fn read(path: &Path, id: &str, icon_folders: &[Vec<PathBuf>]) -> Option<DesktopApp> {
    let text = fs::read_to_string(path).ok()?;

    let fields = main_section(&text);

    if fields.get("Type").copied() != Some("Application") {
        return None;
    }

    if is_true(fields.get("NoDisplay")) || is_true(fields.get("Hidden")) {
        return None;
    }

    // prismshell: перевод по LANG (Name[ru_RU], потом Name[ru]), иначе как есть / a translation by LANG, else as is
    let lang = std::env::var("LC_MESSAGES").or_else(|_| std::env::var("LANG")).unwrap_or_default();
    let full = lang.split('.').next().unwrap_or("").to_string();
    let short = full.split('_').next().unwrap_or("").to_string();
    let local = |key: &str| -> Option<String> {
        if !full.is_empty() {
            if let Some(v) = fields.get(format!("{key}[{full}]").as_str()) {
                return Some(v.to_string());
            }
        }
        if !short.is_empty() {
            if let Some(v) = fields.get(format!("{key}[{short}]").as_str()) {
                return Some(v.to_string());
            }
        }
        fields.get(key).map(|v| v.to_string())
    };
    let name = local("Name")?;
    let exec = exec::strip_field_codes(fields.get("Exec")?);

    let icon = fields.get("Icon").map(|icon| icon.to_string());

    let icon_path = icon.as_deref().and_then(|icon| find_icon(icon, icon_folders));

    let description = local("Comment").or_else(|| local("GenericName"));
    let list = |v: Option<String>| -> Vec<String> {
        v.map(|s| s.split(';').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default()
    };
    let categories = list(fields.get("Categories").map(|v| v.to_string()));
    let mut keywords = list(local("Keywords"));
    // и английские ключевые слова тоже: ищут по-разному / the English keywords too: people search either way
    for k in list(fields.get("Keywords").map(|v| v.to_string())) {
        if !keywords.contains(&k) {
            keywords.push(k);
        }
    }

    Some(DesktopApp {
        name,
        exec,
        icon,
        icon_path,
        description,
        id: id.trim_end_matches(".desktop").to_string(),
        categories,
        keywords,
        generic: local("GenericName"),
        path: path.to_path_buf(),
        wm_class: fields.get("StartupWMClass").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()),
        actions: actions(&text, fields.get("Actions").copied().unwrap_or(""), &full, &short),
    })
}

// prismshell (patch 35): the [Desktop Action id] sections named in Actions=, in that order, translated like the name; an action
// without a name or a command is skipped
fn actions(text: &str, listed: &str, full: &str, short: &str) -> Vec<DesktopAction> {
    let mut sections: HashMap<&str, HashMap<&str, &str>> = HashMap::new();
    let mut current: Option<&str> = None;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            current = line.strip_prefix("[Desktop Action ").and_then(|l| l.strip_suffix(']')).map(str::trim);
            continue;
        }
        let (Some(id), Some((key, value))) = (current, line.split_once('=')) else {
            continue;
        };
        sections.entry(id).or_default().insert(key.trim(), value.trim());
    }
    listed
        .split(';')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .filter_map(|id| {
            let f = sections.get(id)?;
            let name = [format!("Name[{full}]"), format!("Name[{short}]")]
                .iter()
                .filter(|k| !k.ends_with("[]"))
                .find_map(|k| f.get(k.as_str()))
                .or_else(|| f.get("Name"))?
                .to_string();
            let exec = exec::strip_field_codes(f.get("Exec")?);
            (!exec.trim().is_empty()).then_some(DesktopAction { name, exec })
        })
        .collect()
}

#[cfg(test)]
mod action_tests {
    use super::actions;

    const FILE: &str = "[Desktop Entry]\nName=Fox\nExec=fox %u\nActions=new-window;private;broken;\n\n\
        [Desktop Action private]\nName=New Private Window\nName[ru]=Новое приватное окно\nExec=fox --private-window %u\n\n\
        [Desktop Action new-window]\nName=New Window\nExec=fox --new-window %u\n\n\
        [Desktop Action broken]\nName=No command\n\n\
        [Desktop Action unlisted]\nName=Hidden\nExec=fox --secret\n";

    #[test]
    fn listed_actions_come_in_order_and_translated() {
        let a = actions(FILE, "new-window;private;broken;", "ru_RU", "ru");
        let names: Vec<&str> = a.iter().map(|x| x.name()).collect();
        assert_eq!(names, ["New Window", "Новое приватное окно"]);
        assert_eq!(a[1].exec(), "fox --private-window");
    }

    #[test]
    fn no_actions_line_means_none() {
        assert!(actions(FILE, "", "", "").is_empty());
    }
}

// the keys of [Desktop Entry], leaving out translations like Name[de] and the action sections
fn main_section(text: &str) -> HashMap<&str, &str> {
    let mut fields = HashMap::new();

    let mut inside = false;

    for line in text.lines() {
        let line = line.trim();

        if line.starts_with('[') {
            inside = line == "[Desktop Entry]";

            continue;
        }

        if !inside {
            continue;
        }

        let Some((key, value)) = line.split_once('=') else {
            continue;
        };

        fields.insert(key.trim(), value.trim());
    }

    fields
}

fn is_true(value: Option<&&str>) -> bool {
    value.copied() == Some("true")
}

// an icon can be a full path instead of a name from the theme
fn find_icon(icon: &str, icon_folders: &[Vec<PathBuf>]) -> Option<PathBuf> {
    let path = Path::new(icon);

    if path.is_absolute() {
        return Some(path.to_path_buf());
    }

    icons::look_up_icon_file(icon, icon_folders)
}
