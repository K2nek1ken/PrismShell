// fish под стиль шелла (неко, 15.11: «поверап консоли: тема fish, шрифты, вид приглашения, цвет фона — чтобы из темы не
// выбивалось»). Как и с kitty (kitty.rs), шелл пишет только свои файлы:
//   ~/.config/fish/prismshell-theme.fish — цвета подсветки и приглашения из палитры, переписывается сам;
//   ~/.config/fish/conf.d/prismshell.fish — читает его при старте и ещё раз, когда шелл меняет универсальную переменную
//     prism_theme_rev: так открытые fish перекрашиваются сразу, без перезапуска;
//   ~/.config/fish/functions/fish_prompt.fish и fish_right_prompt.fish — приглашение «таблетками», только если файла нет или он
//     наш (метка prismshell-prompt, или старое приглашение из дотфайлов nyash). Свой файл без метки шелл не трогает.
// Выключается в настройках («Тема для fish»): файлы остаются, просто больше не обновляются
// fish in the shell's style (neko, 15 Nov: "power up the console: the fish theme, fonts, the prompt, the background colour, so it
// doesn't stand out of the theme"). As with kitty (kitty.rs), the shell only writes its own files:
//   ~/.config/fish/prismshell-theme.fish: the highlighting and prompt colours from the palette, rewritten by itself;
//   ~/.config/fish/conf.d/prismshell.fish: reads it at start and again whenever the shell changes the universal variable
//     prism_theme_rev, so open fish sessions recolour right away, without a restart;
//   ~/.config/fish/functions/fish_prompt.fish and fish_right_prompt.fish: the "pill" prompt, only when the file is missing or
//     ours (the prismshell-prompt mark, or the old prompt from the nyash dotfiles). A file of neko's own without the mark is left
//     alone.
// Off in the settings ("Theme for fish"): the files stay, they just stop being updated

use std::cell::RefCell;
use std::path::PathBuf;

use crate::theme::{Rgba, Theme};

thread_local! {
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
}

const MARK: &str = "prismshell-prompt";
// метка до переименования / the mark before the rename
const OLD_MARK: &str = "nyashell-prompt";

fn dir() -> PathBuf {
    let base = std::env::var("XDG_CONFIG_HOME").unwrap_or_else(|_| format!("{}/.config", std::env::var("HOME").unwrap_or_default()));
    PathBuf::from(base).join("fish")
}

fn hex(c: Rgba) -> String {
    format!("{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

// a → b на долю k / a toward b by k
fn mix(a: Rgba, b: Rgba, k: f32) -> Rgba {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    Rgba(m(a.0, b.0), m(a.1, b.1), m(a.2, b.2), 255)
}

// приглушённый текст, который ещё читается на фоне терминала (рамке) / dim text that still reads on the terminal's background
pub fn dim(th: &Theme) -> Rgba {
    mix(th.surface_hi, th.text_dim, 0.7)
}

// файл цветов из палитры / the colours file from the palette
pub fn theme_file(th: &Theme) -> String {
    let (acc, acc2, txt, dimc) = (hex(th.accent), hex(th.accent2), hex(th.text), hex(dim(th)));
    let (on_acc, surf, surf_hi, danger) = (hex(th.on_accent), hex(th.surface), hex(th.surface_hi), hex(th.danger));
    // строки и пути — ближе к тексту, но с оттенком второго акцента / strings and paths: close to the text, tinted with accent 2
    let quote = hex(mix(th.text, th.accent2, 0.55));
    let mut out = String::from(
        "# prismshell: цвета fish из палитры шелла, файл переписывается сам — свои правки пиши в config.fish\n\
         # prismshell: fish colours from the shell's palette, this file is rewritten by itself: put your own changes in config.fish\n",
    );
    let set = |out: &mut String, k: &str, v: &str| out.push_str(&format!("set -g {k} {v}\n"));
    // для приглашения / for the prompt
    set(&mut out, "prism_accent", &acc);
    set(&mut out, "prism_accent2", &acc2);
    set(&mut out, "prism_on_accent", &on_acc);
    set(&mut out, "prism_text", &txt);
    set(&mut out, "prism_dim", &dimc);
    set(&mut out, "prism_surface", &surf);
    set(&mut out, "prism_surface_hi", &surf_hi);
    set(&mut out, "prism_danger", &danger);
    // подсветка того, что набираешь / highlighting of what you type
    set(&mut out, "fish_color_normal", &txt);
    set(&mut out, "fish_color_command", &format!("{acc} --bold"));
    set(&mut out, "fish_color_keyword", &acc2);
    set(&mut out, "fish_color_param", &txt);
    set(&mut out, "fish_color_option", &acc2);
    set(&mut out, "fish_color_quote", &quote);
    set(&mut out, "fish_color_redirection", &acc2);
    set(&mut out, "fish_color_operator", &acc2);
    set(&mut out, "fish_color_escape", &acc2);
    set(&mut out, "fish_color_end", &acc2);
    set(&mut out, "fish_color_error", &danger);
    set(&mut out, "fish_color_comment", &format!("{dimc} --italics"));
    set(&mut out, "fish_color_autosuggestion", &dimc);
    set(&mut out, "fish_color_valid_path", "--underline");
    set(&mut out, "fish_color_cwd", &acc);
    set(&mut out, "fish_color_cwd_root", &danger);
    set(&mut out, "fish_color_user", &acc2);
    set(&mut out, "fish_color_host", &acc2);
    set(&mut out, "fish_color_cancel", &format!("{danger} --reverse"));
    set(&mut out, "fish_color_selection", &format!("{on_acc} --background={acc}"));
    set(&mut out, "fish_color_search_match", &format!("--background={surf_hi}"));
    set(&mut out, "fish_color_history_current", &format!("{acc} --bold"));
    // список дополнений (Tab) / the completion list (Tab)
    set(&mut out, "fish_pager_color_prefix", &format!("{acc} --bold"));
    set(&mut out, "fish_pager_color_completion", &txt);
    set(&mut out, "fish_pager_color_description", &dimc);
    set(&mut out, "fish_pager_color_progress", &format!("{on_acc} --background={acc}"));
    set(&mut out, "fish_pager_color_selected_background", &format!("--background={surf_hi}"));
    set(&mut out, "fish_pager_color_selected_prefix", &format!("{acc} --bold"));
    out
}

const CONF_D: &str = r#"# prismshell: подключает цвета шелла (prismshell-theme.fish) и перечитывает их, когда шелл сменил палитру
# prismshell: hooks up the shell's colours (prismshell-theme.fish) and rereads them when the shell changes the palette
function __prism_theme --on-variable prism_theme_rev
    test -r $__fish_config_dir/prismshell-theme.fish; and source $__fish_config_dir/prismshell-theme.fish
    # перекрасить уже нарисованное приглашение / repaint the prompt already on screen
    status is-interactive; and commandline -f repaint 2>/dev/null
end
__prism_theme
"#;

const PROMPT: &str = r#"# prismshell-prompt — приглашение шелла «таблетками» в его цветах; этот файл пишет шелл. Хочешь своё — убери эту строку,
# и шелл перестанет его трогать / the shell's "pill" prompt in its colours; the shell writes this file. Want your own? Remove
# this line and the shell will leave it alone
#   ( 02:25 · 15.11 ) ( ~/папка )  [ветка]* ❯
function fish_prompt
    set -l last $status
    set -q prism_accent; or set -l prism_accent magenta
    set -q prism_accent2; or set -l prism_accent2 yellow
    set -q prism_on_accent; or set -l prism_on_accent black
    set -q prism_text; or set -l prism_text normal
    set -q prism_dim; or set -l prism_dim brblack
    set -q prism_surface_hi; or set -l prism_surface_hi brblack
    set -q prism_danger; or set -l prism_danger red

    # таблетка: скруглённые края — символы Nerd Fonts цвета самой таблетки / a pill: the round ends are Nerd Fonts glyphs in
    # the pill's colour
    function __prism_pill -a bg fg text bold
        set_color $bg; echo -n \ue0b6
        if test "$bold" = 1
            set_color --bold $fg -b $bg
        else
            set_color $fg -b $bg
        end
        echo -n $text
        set_color normal; set_color $bg; echo -n \ue0b4
        set_color normal
    end

    # время и дата — тихой таблеткой / the time and date as a quiet pill
    set_color $prism_surface_hi; echo -n \ue0b6
    set_color $prism_text -b $prism_surface_hi; echo -n (date +%H:%M)
    set_color $prism_dim -b $prism_surface_hi; echo -n ' · '(date +%d.%m)
    set_color normal; set_color $prism_surface_hi; echo -n \ue0b4
    set_color normal
    echo -n ' '

    # по ssh — ещё и машина / over ssh, the machine too
    if set -q SSH_CONNECTION
        set_color $prism_accent2; echo -n '@'(prompt_hostname)' '
    end

    # папка — таблеткой акцента / the folder as an accent pill
    __prism_pill $prism_accent $prism_on_accent (prompt_pwd --full-length-dirs 2) 1

    # ветка git, если мы в репозитории / the git branch, if we're in a repository
    set -l branch (command git branch --show-current 2>/dev/null)
    if test -n "$branch"
        set_color $prism_accent2; echo -n '  '\ue725' '$branch
        command git diff --quiet --ignore-submodules HEAD 2>/dev/null; or echo -n '*'
    end

    # стрелка; упала прошлая команда — её код и красная стрелка / the arrow; the last command failed: its code and a red arrow
    if test $last -ne 0
        set_color --bold $prism_danger; echo -n " $last ❯ "
    else
        set_color --bold $prism_accent; echo -n ' ❯ '
    end
    set_color normal
end
"#;

const RIGHT_PROMPT: &str = r#"# prismshell-prompt — справа: сколько шла долгая команда; этот файл пишет шелл (убери эту строку — перестанет)
# on the right: how long a long command took; the shell writes this file (remove this line and it stops)
function fish_right_prompt
    if test $CMD_DURATION -gt 3000
        set -q prism_dim; or set -l prism_dim brblack
        set_color $prism_dim
        echo -n (math -s1 $CMD_DURATION / 1000)'с'
        set_color normal
    end
end
"#;

// Ctrl+W/S/A/D — стрелки в командной строке fish (настройка «wasdArrows»). Только в самой строке: запущенные программы (vim,
// htop) получают эти клавиши как обычно — поэтому fish, а не kitty. Включается и выключается сразу во всех открытых fish через
// универсальную переменную prism_wasd. Ctrl+D на пустой строке, как и раньше, закрывает терминал
// Ctrl+W/S/A/D as the arrows on fish's command line ("wasdArrows"). Only on the line itself: running programs (vim, htop) get these
// keys as usual, hence fish and not kitty. Switched on and off at once in every open fish through the universal variable prism_wasd.
// Ctrl+D on an empty line still closes the terminal, as before
const KEYS: &str = r#"# prismshell: Ctrl+W/S/A/D — стрелки в командной строке, если включено в настройках шелла («Ввод → клавиатура»).
# Файл пишет шелл. / The shell writes this file: Ctrl+W/S/A/D as the arrows on the command line, if on in the shell's settings.
function __prism_wasd --on-variable prism_wasd
    set -l modes default
    test "$fish_key_bindings" = fish_vi_key_bindings; and set modes insert
    # fish 4 зовёт клавиши по именам (ctrl-w); старое \cw у него с kitty срабатывало от Alt (неко, 16.12)
    # fish 4 names keys (ctrl-w); the old \cw fired on Alt there with kitty (neko, 16 Dec)
    set -l w \cw; set -l s \cs; set -l a \ca; set -l d \cd
    if test (string split . -- $version)[1] -ge 4 2>/dev/null
        set w ctrl-w; set s ctrl-s; set a ctrl-a; set d ctrl-d
    end
    for m in $modes
        if test "$prism_wasd" = 1
            bind -M $m $w up-or-search
            bind -M $m $s down-or-search
            bind -M $m $a backward-char
            # → в конце строки принимает подсказку fish; на пустой строке — выход, как раньше
            # → at the end of the line accepts fish's suggestion; on an empty line it exits, as before
            bind -M $m $d 'if test -z (commandline | string collect); commandline -f delete-or-exit; else; commandline -f forward-char; end'
        else
            # обычные значения fish / fish's usual ones
            bind -M $m $w backward-kill-path-component
            bind -M $m $s pager-toggle-search
            bind -M $m $a beginning-of-line
            bind -M $m $d delete-or-exit
        end
    end
end
# после стандартных привязок, иначе они перекроют наши / after the default bindings, or they override ours
function __prism_wasd_late --on-event fish_prompt
    functions -e __prism_wasd_late
    __prism_wasd
end
"#;

static KEYS_LAST: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

// звук при запросе пароля sudo (неко, 16.12): обёртка в fish звучит, только если sudo и правда спросит пароль (sudo -n не
// прошёл), сам звук включается в настройках («Звуки системы → Звук при запросе прав»)
// a sound when sudo asks for the password (neko, 16 Dec): the fish wrapper sounds only if sudo will really ask (sudo -n failed);
// the sound itself is switched on in the settings ("System sounds → A sound on a request for rights")
fn sudo_hook(bin: &str) -> String {
    format!(r#"# prismshell: звук, когда sudo спрашивает пароль (настройки шелла: «Звуки системы»). Файл пишет шелл.
# The shell writes this file: a sound when sudo asks for the password.
function sudo --wraps sudo
    if not command sudo -n true 2>/dev/null
        command {bin} ipc sound auth >/dev/null 2>&1 &
        disown 2>/dev/null
    end
    command sudo $argv
end
"#, bin = bin)
}

static SUDO_LAST: std::sync::Mutex<Option<bool>> = std::sync::Mutex::new(None);

pub fn sudo_sound(th: &Theme) {
    let on = th.b("systemSounds", false) && th.b("sound_auth", false);
    {
        let mut last = SUDO_LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *last == Some(on) {
            return;
        }
        *last = Some(on);
    }
    crate::sys::bg(move || {
        let f = dir().join("conf.d/prismshell-sudo.fish");
        if on {
            if dir().exists() {
                put(&f, &sudo_hook(&crate::guard::bin()));
            }
        } else if std::fs::read_to_string(&f).is_ok_and(|s| s.contains("prismshell")) {
            let _ = std::fs::remove_file(&f);
        }
    });
}

// файл привязок и переменная, если что-то изменилось / the bindings file and the variable, if anything changed
pub fn keys(th: &Theme) {
    let on = th.b("wasdArrows", false);
    {
        let mut last = KEYS_LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if *last == Some(on) {
            return;
        }
        *last = Some(on);
    }
    crate::sys::bg(move || {
        let d = dir();
        if !d.exists() && !crate::sys::run(&["sh", "-c", "command -v fish"]).ok {
            return;
        }
        let f = d.join("conf.d/prismshell-keys.fish");
        // выключено и файла не было — не заводим его зря / off and no file yet: don't create one for nothing
        if !on && !f.exists() {
            return;
        }
        put(&f, KEYS);
        crate::sys::run(&["timeout", "5", "fish", "-c", &format!("set -U prism_wasd {}", u8::from(on))]);
    });
}

// наш ли файл: нет его, наша метка или старое приглашение из дотфайлов nyash / whether the file is ours: missing, our mark, or the
// old prompt from the nyash dotfiles
fn ours(path: &std::path::Path) -> bool {
    match std::fs::read_to_string(path) {
        Err(_) => true,
        Ok(s) => s.contains(MARK) || s.contains(OLD_MARK) || s.contains("conf.d/nyash-colors.fish") || s.contains("время и дата теперь слева"),
    }
}

// записать, если изменилось; true — записали / write if changed; true when written
fn put(path: &std::path::Path, text: &str) -> bool {
    if std::fs::read_to_string(path).ok().as_deref() == Some(text) {
        return false;
    }
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    std::fs::write(path, text).is_ok()
}

pub fn refresh(th: &Theme) {
    if !th.b("fishTheme", true) {
        return;
    }
    let text = theme_file(th);
    if LAST.with(|l| l.borrow().as_deref() == Some(text.as_str())) {
        return;
    }
    LAST.with(|l| *l.borrow_mut() = Some(text.clone()));
    crate::sys::bg(move || {
        let d = dir();
        // fish не стоит — ничего не трогаем / fish isn't installed: touch nothing
        if !d.exists() && !crate::sys::run(&["sh", "-c", "command -v fish"]).ok {
            return;
        }
        let mut changed = put(&d.join("prismshell-theme.fish"), &text);
        changed |= put(&d.join("conf.d/prismshell.fish"), CONF_D);
        for (name, body) in [("fish_prompt.fish", PROMPT), ("fish_right_prompt.fish", RIGHT_PROMPT)] {
            let f = d.join("functions").join(name);
            if ours(&f) {
                // старое приглашение — один раз в копию / the old prompt into a copy, once
                let bak = d.join("functions").join(format!("{name}.bak-prismshell"));
                if f.exists() && !bak.exists() && std::fs::read_to_string(&f).is_ok_and(|s| !s.contains(MARK) && !s.contains(OLD_MARK)) {
                    let _ = std::fs::copy(&f, &bak);
                }
                changed |= put(&f, body);
            }
        }
        // открытые fish перечитывают цвета по смене универсальной переменной / open fish sessions reread the colours when the
        // universal variable changes
        if changed {
            let rev = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            crate::sys::run(&["timeout", "5", "fish", "-c", &format!("set -U prism_theme_rev {rev}")]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_dotfile_prompt_counts_as_ours() {
        let d = std::env::temp_dir().join(format!("prism-fish-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&d);
        let f = d.join("p.fish");
        assert!(ours(&f));
        std::fs::write(&f, "# ┃21:45┃ — цвета палитры (conf.d/nyash-colors.fish)\nfunction fish_prompt\nend\n").unwrap();
        assert!(ours(&f));
        std::fs::write(&f, "function fish_prompt\n echo mine\nend\n").unwrap();
        assert!(!ours(&f));
        let _ = std::fs::remove_dir_all(&d);
    }
}
