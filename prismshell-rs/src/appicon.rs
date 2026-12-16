// значок и ярлык настроек (неко: «было бы неплохо создать свой значок для настроек системы»). Шестерёнка — фигура Sunny из
// Material 3 Expressive с дыркой посередине (та же, что значок «settings» в шелле, assets/icons/settings.svg), в цветах
// палитры: шестерёнка — светлый тон акцента, в дырке — точка третьим акцентом, как у цветка дня. Шелл кладёт значок в
// ~/.local/share/icons/hicolor/scalable/apps/prismshell-settings.svg и ярлык prismshell-settings.desktop, поэтому настройки
// находятся в лаунчере и у любой программы, которая показывает ярлыки, а у окна настроек (app id prismshell-settings) —
// свой значок. Перерисовывается при смене палитры, как курсор и папки nyacoins.
// the settings icon and shortcut (neko: "it'd be nice to make our own icon for the system settings"). The gear is Material 3
// Expressive's Sunny shape with a hole in the middle (the same as the shell's "settings" icon, assets/icons/settings.svg), in
// the palette's colours: the gear a light accent tone, a dot of the third accent in the hole, like the day's flower. The shell
// puts the icon into ~/.local/share/icons/hicolor/scalable/apps/prismshell-settings.svg and the prismshell-settings.desktop
// shortcut, so the settings show up in the launcher and in any program that shows shortcuts, and the settings window (app id
// prismshell-settings) gets its own icon. Redrawn on a palette change, like the cursor and the nyacoins folders.

use std::fs;
use std::path::PathBuf;

use crate::shapes::{self, M3};
use crate::theme::{Rgba, Theme, from_hsl, to_hsl};

const NAME: &str = "prismshell-settings";

fn tone(base: Rgba, l: f32, k: f32) -> String {
    let (h, s, _) = to_hsl(base);
    let c = from_hsl(h, (s * k).min(0.95), l);
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

// значок 128×128: шестерёнка с дыркой (обратный круг — дырка при любом правиле заливки) и точка в ней
// the 128×128 icon: a gear with a hole (a reversed circle is a hole under either fill rule) and a dot in it
fn svg(th: &Theme) -> String {
    let (gear, edge, dot) = (tone(th.accent, 0.8, 1.1), tone(th.accent, 0.3, 0.8), tone(th.accent3, 0.72, 1.15));
    let d = shapes::svg(M3::Sunny, 64.0, 64.0, 58.0, 0.0);
    let r = 21.0;
    format!(concat!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128">"#,
        r#"<path fill="{gear}" stroke="{edge}" stroke-width="2" stroke-linejoin="round" d="{d}M{a} 64A{r} {r} 0 1 0 {b} 64A{r} {r} 0 1 0 {a} 64Z"/>"#,
        r#"<circle cx="64" cy="64" r="11" fill="{dot}"/></svg>"#, "\n"),
        gear = gear, edge = edge, d = d, a = 64.0 + r, b = 64.0 - r, r = r, dot = dot)
}

fn desktop() -> String {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "prismshell".into());
    format!(concat!(
        "[Desktop Entry]\nType=Application\nName=Settings\nName[ru]=Настройки\nGenericName=prismshell settings\n",
        "GenericName[ru]=Настройки prismshell\nComment=Look, bar, windows, input, sound and the rest of the shell\n",
        "Comment[ru]=Вид, панель, окна, ввод, звук и всё остальное в шелле\nExec={} ipc settings\nIcon={}\n",
        "Categories=Settings;System;\nKeywords=settings;preferences;prismshell;настройки;параметры;\n",
        "StartupWMClass={}\n"), exe, NAME, NAME)
}

// записать, только если отличается (как шрифты) / write only if it differs (like the fonts)
fn put(path: PathBuf, text: &str) {
    if fs::read_to_string(&path).ok().as_deref() == Some(text) {
        return;
    }
    if let Some(dir) = path.parent() {
        let _ = fs::create_dir_all(dir);
    }
    let _ = fs::write(&path, text);
}

// при запуске и при смене палитры / at start and on a palette change
pub fn refresh(th: &Theme) {
    put(home().join(format!(".local/share/icons/hicolor/scalable/apps/{NAME}.svg")), &svg(th));
    put(home().join(format!(".local/share/applications/{NAME}.desktop")), &desktop());
}
