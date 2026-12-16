// тема kitty под стиль шелла (неко, 12.11: «тема kitty» — терминал в тех же цветах, что шелл). Шелл пишет свой файл
// ~/.config/kitty/prismshell.conf из палитры (фон — рамка, текст, курсор и выделение — акцентом, 16 цветов ANSI — свои оттенки,
// чуть подтянутые к акценту), а в kitty.conf один раз добавляет строку `include prismshell.conf` в конец: всё, что неко
// впишет ниже, перебьёт тему. Палитра поменялась (обои, монохром) — файл переписывается, и открытые kitty перечитывают его
// по SIGUSR1. Выключается в настройках («Тема для kitty»): тогда файл и строка остаются, просто больше не обновляются
// a kitty theme in the shell's style (neko, 12 Nov: "the kitty theme": the terminal in the shell's colours). The shell writes its
// own ~/.config/kitty/prismshell.conf from the palette (the background is the frame, the text, the cursor and selection in the
// accent, 16 ANSI colours its own shades pulled a little toward the accent) and once adds an `include prismshell.conf` line at the
// end of kitty.conf: anything neko writes below it beats the theme. When the palette changes (the wallpaper, mono) the file is
// rewritten and open kittys reread it on SIGUSR1. Off in the settings ("Theme for kitty"): the file and the line stay, they just
// stop being updated

use std::cell::RefCell;
use std::path::PathBuf;

use crate::theme::{Rgba, Theme, from_hsl, to_hsl};

thread_local! {
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn dir() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", std::env::var("HOME").unwrap_or_default()));
    PathBuf::from(base).join("kitty")
}

fn hex(c: Rgba) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

// оттенок h, подтянутый к акценту на долю k (по кратчайшему пути) / the hue h pulled toward the accent by k (the short way)
fn pull(h: f32, to: f32, k: f32) -> f32 {
    let d = ((to - h + 540.0) % 360.0) - 180.0;
    h + d * k
}

// текст файла темы из палитры / the theme file's text from the palette
pub fn conf(th: &Theme) -> String {
    let (ah, as_, _) = to_hsl(th.accent);
    // монохром — серые ANSI тоже не нужны: цвета терминала остаются цветными, но спокойнее / mono: the ANSI colours stay coloured
    // but calmer
    let sat = if as_ < 0.12 { 0.38 } else { 0.55 };
    let tint = if as_ < 0.12 { 0.0 } else { 0.12 };
    let ansi = |h: f32, l: f32| hex(from_hsl(pull(h, ah, tint), sat, l));
    // красный, зелёный, жёлтый, синий, пурпурный, голубой / red, green, yellow, blue, magenta, cyan
    let hues = [4.0, 128.0, 44.0, 216.0, 300.0, 184.0];
    let mut out = String::from(
        "# prismshell: тема из палитры шелла, файл переписывается сам — свои правки пиши в kitty.conf ниже строки include\n\
         # prismshell: a theme from the shell's palette, this file is rewritten by itself: put your own changes in kitty.conf below the include line\n",
    );
    let line = |out: &mut String, k: &str, v: String| out.push_str(&format!("{k} {v}\n"));
    line(&mut out, "background", hex(th.frame));
    line(&mut out, "foreground", hex(th.text));
    line(&mut out, "cursor", hex(th.accent));
    line(&mut out, "cursor_text_color", hex(th.on_accent));
    line(&mut out, "selection_background", hex(th.accent));
    line(&mut out, "selection_foreground", hex(th.on_accent));
    line(&mut out, "url_color", hex(th.accent));
    line(&mut out, "active_border_color", hex(th.accent));
    line(&mut out, "inactive_border_color", hex(th.surface_hi));
    line(&mut out, "active_tab_background", hex(th.accent));
    line(&mut out, "active_tab_foreground", hex(th.on_accent));
    line(&mut out, "inactive_tab_background", hex(th.surface));
    line(&mut out, "inactive_tab_foreground", hex(th.text_dim));
    line(&mut out, "tab_bar_background", hex(th.frame));
    line(&mut out, "color0", hex(th.surface));
    // «ярко-чёрный» — приглушённый текст (подсказки fish, даты, комментарии): раньше он был цветом плашки и почти пропадал на
    // фоне / "bright black" is dim text (fish suggestions, dates, comments): it used to be the plate colour and nearly vanished
    line(&mut out, "color8", hex(crate::fish::dim(th)));
    for (i, h) in hues.iter().enumerate() {
        // пурпурный — сам акцент, как было в старом шелле: логотип fastfetch и подписи программ, которые красят «magenta»,
        // выходят в цвет шелла / magenta is the accent itself, as in the old shell: the fastfetch logo and whatever paints in
        // "magenta" comes out in the shell's colour
        if i == 4 {
            line(&mut out, "color5", hex(th.accent));
            line(&mut out, "color13", hex(from_hsl(to_hsl(th.accent).0, to_hsl(th.accent).1, crate::theme::flip(0.78))));
            continue;
        }
        // в светлой теме цвета темнее — на светлом фоне / darker colours on a light background in the light theme
        line(&mut out, &format!("color{}", i + 1), ansi(*h, crate::theme::flip(0.62)));
        line(&mut out, &format!("color{}", i + 9), ansi(*h, crate::theme::flip(0.74)));
    }
    line(&mut out, "color7", hex(th.text_dim));
    line(&mut out, "color15", hex(th.text));
    // вид окна — как у шелла: поля, скруглённые вкладки / the window's look like the shell's: padding, rounded tabs
    line(&mut out, "window_padding_width", String::from("10"));
    line(&mut out, "tab_bar_style", String::from("powerline"));
    line(&mut out, "tab_powerline_style", String::from("round"));
    line(&mut out, "cursor_shape", String::from("beam"));
    // шрифт — тот же, что у шелла: Prismspace Type (моноширинный, внутри значки Nerd Fonts — их рисует приглашение fish)
    // the font is the shell's own: Prismspace Type (monospaced, with Nerd Fonts icons inside, which the fish prompt draws)
    if th.b("kittyFont", true) {
        line(&mut out, "font_family", String::from("Prismspace Type"));
        line(&mut out, "bold_font", String::from("auto"));
        line(&mut out, "italic_font", String::from("auto"));
        line(&mut out, "modify_font", String::from("cell_height 112%"));
    }
    out
}

// после смены палитры: переписать файл и перечитать открытые kitty / after a palette change: rewrite the file and make open
// kittys reread it
pub fn refresh(th: &Theme) {
    if !th.b("kittyTheme", true) {
        return;
    }
    let text = conf(th);
    if LAST.with(|l| l.borrow().as_deref() == Some(text.as_str())) {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = Some(text.clone()));
    crate::sys::bg(move || {
        let d = dir();
        // kitty не стоит (нет ни папки, ни программы) — ничего не трогаем / kitty isn't installed (neither the folder nor the
        // program): touch nothing
        if !d.exists() && !crate::sys::run(&["sh", "-c", "command -v kitty"]).ok {
            return;
        }
        let file = d.join("prismshell.conf");
        if std::fs::read_to_string(&file).ok().as_deref() == Some(text.as_str()) {
            return;
        }
        let _ = std::fs::create_dir_all(&d);
        if std::fs::write(&file, &text).is_err() {
            return;
        }
        // строка include — один раз, в конец; её может убрать сам неко, и тогда шелл её не вернёт (помнит по метке)
        // the include line once, at the end; neko can remove it, and then the shell won't bring it back (remembered by a mark)
        let main = d.join("kitty.conf");
        let mark = d.join(".prismshell-included");
        // до переименования строка была `include nyashell.conf`: меняем её на месте, старый файл темы больше не нужен
        // before the rename the line was `include nyashell.conf`: change it in place, the old theme file isn't needed any more
        let old_mark = d.join(".nyashell-included");
        if old_mark.exists() && !mark.exists() {
            let cur = std::fs::read_to_string(&main).unwrap_or_default();
            if cur.lines().any(|l| l.trim() == "include nyashell.conf") {
                let body: Vec<String> = cur.lines().map(|l| if l.trim() == "include nyashell.conf" { String::from("include prismshell.conf") }
                    else { l.replace("тема шелла nyashell", "тема шелла prismshell").replace("the nyashell theme", "the prismshell theme") }).collect();
                let _ = std::fs::write(&main, body.join("\n") + "\n");
                let _ = std::fs::remove_file(d.join("nyashell.conf"));
            }
            let _ = std::fs::write(&mark, "");
            let _ = std::fs::remove_file(&old_mark);
        }
        if !mark.exists() {
            let cur = std::fs::read_to_string(&main).unwrap_or_default();
            if !cur.lines().any(|l| l.trim() == "include prismshell.conf") {
                if main.exists() {
                    let _ = std::fs::copy(&main, d.join("kitty.conf.bak-prismshell"));
                }
                let mut body = cur;
                if !body.is_empty() && !body.ends_with('\n') {
                    body.push('\n');
                }
                body.push_str("\n# тема шелла prismshell (цвета из его палитры) / the prismshell theme (colours from its palette)\ninclude prismshell.conf\n");
                let _ = std::fs::write(&main, body);
            }
            let _ = std::fs::write(&mark, "");
        }
        crate::sys::run(&["pkill", "-USR1", "-x", "kitty"]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hue_pull_takes_the_short_way() {
        assert!((pull(350.0, 10.0, 0.5) - 360.0).abs() < 0.01);
        assert!((pull(10.0, 350.0, 0.5) - 0.0).abs() < 0.01);
        assert!((pull(100.0, 200.0, 0.0) - 100.0).abs() < 0.01);
    }
}
