// два диалекта конфига mango / the two dialects of the mango config
//
// mango 0.19 переименовал почти все ключи конфига (коммит 8adc6bc3 «break: Standardize all configuration formats»): borderpx →
// border_px, focuscolor → focus_color, windowrule → window_rule, appid → app_id, isfloating → is_floating… — и старых имён не
// понимает. Шелл внутри говорит старыми именами (так написан весь его код и тесты), а файл на диске — на языке того mango,
// что стоит: всё прочитанное приводится к старым именам (from_disk), всё записываемое — к языку mango (to_disk). Опции нашего
// патча: в старом mango nya_*, в новом prism_* (переименованы вместе с переносом патча).
// Таблица выведена из диффа того коммита (строки ключей в разборщике), а не написана руками; четыре опции mango убрал совсем.
// mango 0.19 renamed nearly every config key (commit 8adc6bc3 "break: Standardize all configuration formats"): borderpx →
// border_px, focuscolor → focus_color, windowrule → window_rule, appid → app_id, isfloating → is_floating…, and doesn't understand
// the old names. The shell speaks the old names inside (all its code and tests are written that way), while the file on disk
// speaks the language of the installed mango: everything read is brought to the old names (from_disk), everything written to
// mango's language (to_disk). Our patch's options: nya_* in the old mango, prism_* in the new (renamed with the patch's port).
// The table comes from that commit's diff (the key strings in the parser), not written by hand; mango dropped four options.

use std::sync::OnceLock;

pub const RENAMED: &[(&str, &str)] = &[
    ("animation_curve_opafadein", "animation_curve_opacity_fade_in"),
    ("animation_curve_opafadeout", "animation_curve_opacity_fade_out"),
    ("appid", "app_id"),
    ("bordercolor", "border_color"),
    ("borderpx", "border_px"),
    ("default_mfact", "default_master_factor"),
    ("default_nmaster", "default_master_count"),
    ("devicerule", "device_rule"),
    ("dropcolor", "drop_color"),
    ("dwindle_hsplit", "dwindle_horizontal_split"),
    ("dwindle_vsplit", "dwindle_vertical_split"),
    ("exec-once", "exec_once"),
    ("fadein_begin_opacity", "fade_in_begin_opacity"),
    ("fadeout_begin_opacity", "fade_out_begin_opacity"),
    ("focuscolor", "focus_color"),
    ("focusdir_only_zone_overlap", "focus_direction_only_zone_overlap"),
    ("force_fakemaximize", "force_fake_maximize"),
    ("gappih", "gap_inner_horizontal"),
    ("gappiv", "gap_inner_vertical"),
    ("gappoh", "gap_outer_horizontal"),
    ("gappov", "gap_outer_vertical"),
    ("globalcolor", "global_color"),
    ("globalkeybinding", "global_key_binding"),
    ("idleinhibit_ignore_visible", "idle_inhibit_ignore_visible"),
    ("idleinhibit_when_focus", "idle_inhibit_when_focus"),
    ("idleinhibit_when_fullscreen", "idle_inhibit_when_fullscreen"),
    ("isfakefullscreen", "is_fake_fullscreen"),
    ("isfloating", "is_floating"),
    ("isfullscreen", "is_fullscreen"),
    ("isglobal", "is_global"),
    ("isnamedscratchpad", "is_named_scratchpad"),
    ("isnoanimation", "no_animation"),
    ("isnoborder", "no_border"),
    ("isnoradius", "no_radius"),
    ("isnoshadow", "no_shadow"),
    ("isnosizehint", "no_size_hint"),
    ("isopensilent", "is_open_silent"),
    ("isoverlay", "is_overlay"),
    ("istagsilent", "is_tag_silent"),
    ("isterm", "is_term"),
    ("isunglobal", "is_unmanaged_global"),
    ("keymode", "key_mode"),
    ("layerrule", "layer_rule"),
    ("maximizescreencolor", "maximized_screen_color"),
    ("mfact", "master_factor"),
    ("monitorrule", "monitor_rule"),
    ("nmaster", "master_count"),
    ("noanim", "no_animation"),
    ("noblur", "no_blur"),
    ("nofadein", "no_fade_in"),
    ("nofadeout", "no_fade_out"),
    ("nofocus", "no_focus"),
    ("noshadow", "no_shadow"),
    ("noswallow", "no_swallow"),
    ("numlockon", "numlock_on"),
    ("offsetx", "offset_x"),
    ("offsety", "offset_y"),
    ("overlaycolor", "overlay_color"),
    ("overviewgappi", "overview_gap_inner"),
    ("overviewgappo", "overview_gap_outer"),
    ("rootcolor", "root_color"),
    ("scratchpadcolor", "scratchpad_color"),
    ("shadowscolor", "shadows_color"),
    ("sloppyfocus", "sloppy_focus"),
    ("smartgaps", "smart_gaps"),
    ("source-optional", "source_optional"),
    ("special_gappih", "special_gap_inner_horizontal"),
    ("special_gappiv", "special_gap_inner_vertical"),
    ("special_gappoh", "special_gap_outer_horizontal"),
    ("special_gappov", "special_gap_outer_vertical"),
    ("splitcolor", "split_color"),
    ("syncobj_enable", "sync_obj_enable"),
    ("tagrule", "tag_rule"),
    ("urgentcolor", "urgent_color"),
    ("warpcursor", "warp_cursor"),
    ("windowrule", "window_rule"),
    ("windowrule-once", "window_rule_once"),
];

// убраны в 0.19 без замены / removed in 0.19 with no replacement
pub const REMOVED: &[&str] = &["drag_floating_refresh_interval", "drag_tile_refresh_interval", "drag_tile_small", "dwindle_smart_resize"];

// строки-правила: внутри у них поля «имя:значение», имена тоже переименованы / rule lines: they hold "name:value" fields whose names
// were renamed too
const RULES: &[&str] = &["windowrule", "windowrule-once", "layerrule", "monitorrule", "tagrule", "devicerule"];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dialect {
    // mango 0.19+: новые имена / mango 0.19+: the new names
    pub new_names: bool,
    // опции патча называются prism_* / the patch's options are called prism_*
    pub prism: bool,
    // частицы рисует сам mango (prism/particles.c) / mango draws the particles itself (prism/particles.c)
    pub particles: bool,
}

pub const OLD: Dialect = Dialect { new_names: false, prism: false, particles: false };

// запущенный mango: его файл через /proc/<pid>/exe — даже если на диске уже лежит новый (до перезахода в сеанс работает старый)
// the running mango: its binary via /proc/<pid>/exe — even when a new one is already on disk (the old one runs until the next login)
fn running_mango() -> Option<std::path::PathBuf> {
    let me = unsafe { libc::getuid() };
    for e in std::fs::read_dir("/proc").ok()?.flatten() {
        let name = e.file_name();
        let Some(pid) = name.to_str().filter(|n| n.bytes().all(|b| b.is_ascii_digit())) else { continue };
        if std::fs::read_to_string(format!("/proc/{pid}/comm")).map(|c| c.trim() != "mango").unwrap_or(true) {
            continue;
        }
        use std::os::unix::fs::MetadataExt;
        if std::fs::metadata(format!("/proc/{pid}")).map(|m| m.uid() != me).unwrap_or(true) {
            continue;
        }
        return Some(std::path::PathBuf::from(format!("/proc/{pid}/exe")));
    }
    None
}

fn on_disk_mango() -> Option<std::path::PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("mango")).find(|p| p.is_file()))
        .or_else(|| ["/usr/local/bin/mango", "/usr/bin/mango"].iter().map(std::path::PathBuf::from).find(|p| p.is_file()))
}

fn has(bytes: &[u8], word: &str) -> bool {
    let w = word.as_bytes();
    bytes.windows(w.len()).any(|x| x == w)
}

// язык установленного mango: смотрим строки в его файле (один раз за запуск шелла; mango меняется только с перезапуском сеанса)
// the installed mango's language: look at the strings in its binary (once per shell start; mango only changes with a new session)
pub fn installed() -> Dialect {
    static D: OnceLock<Dialect> = OnceLock::new();
    *D.get_or_init(|| dialect_of(running_mango().or_else(on_disk_mango)))
}

fn dialect_of(bin: Option<std::path::PathBuf>) -> Dialect {
    // файл читается один раз на все проверки / the binary is read once for all the checks
    let bytes = bin.and_then(|p| std::fs::read(p).ok()).unwrap_or_default();
    Dialect {
        new_names: has(&bytes, "gap_inner_horizontal"),
        prism: has(&bytes, "prism_scroller_half"),
        particles: has(&bytes, "prism_particles_pause_windows"),
    }
}

// язык mango на диске (для ручного «prismshell migrate-mango-config» после сборки) / the language of the mango on disk
pub fn on_disk() -> Dialect {
    dialect_of(on_disk_mango())
}

fn map(name: &str, to_new: bool) -> &str {
    RENAMED.iter().find(|(o, n)| if to_new { *o == name } else { *n == name }).map_or(name, |(o, n)| if to_new { n } else { o })
}

fn patch_name(name: &str, d: Dialect) -> String {
    match (d.prism, name.strip_prefix("nya_"), name.strip_prefix("prism_")) {
        (true, Some(rest), _) => format!("prism_{rest}"),
        (false, _, Some(rest)) => format!("nya_{rest}"),
        _ => name.to_string(),
    }
}

// одно имя ключа в язык d (из старого) / one key name into dialect d (from the old one)
pub fn key_to(name: &str, d: Dialect) -> String {
    let n = if d.new_names { map(name, true) } else { name };
    patch_name(n, d)
}

pub fn key(name: &str) -> String {
    key_to(name, installed())
}

// в новое no_animation/no_shadow слились два старых имени: у правил слоёв noanim/noshadow, у правил окон isnoanimation/isnoshadow
// two old names merged into the new no_animation/no_shadow: layer rules had noanim/noshadow, window rules isnoanimation/isnoshadow
fn field_from(name: &str, layer: bool) -> &str {
    match (name, layer) {
        ("no_animation", true) => "noanim",
        ("no_shadow", true) => "noshadow",
        ("no_animation", false) => "isnoanimation",
        ("no_shadow", false) => "isnoshadow",
        _ => map(name, false),
    }
}

// поля правила: «appid:^mpv$,isfloating:1» — переименовать имена полей / a rule's fields: rename the field names
fn fields(value: &str, to_new: bool, d: Dialect, layer: bool) -> String {
    let mut out = String::with_capacity(value.len() + 8);
    let mut at_field = true;
    let mut word = String::new();
    for ch in value.chars() {
        if at_field && (ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '_' || ch == '-') {
            word.push(ch);
            continue;
        }
        if at_field && ch == ':' && !word.is_empty() {
            let named = if !to_new { field_from(&word, layer) } else if d.new_names { map(&word, true) } else { word.as_str() };
            out.push_str(&patch_name(named, if to_new { d } else { OLD }));
            out.push(':');
            word.clear();
            at_field = false;
            continue;
        }
        out.push_str(&word);
        word.clear();
        out.push(ch);
        // новое поле начинается после запятой (запятая внутри регулярки «{1,3}» даст лишь пустую попытку)
        // a new field starts after a comma (a comma inside a regex "{1,3}" only makes an empty try)
        at_field = ch == ',';
    }
    out.push_str(&word);
    out
}

// строка конфига → язык d / a config line → dialect d
pub fn line_to(line: &str, d: Dialect) -> String {
    convert(line, true, d)
}

// строка с диска → старые имена / a line from disk → the old names
pub fn line_from(line: &str) -> String {
    convert(line, false, OLD)
}

fn convert(line: &str, to_new: bool, d: Dialect) -> String {
    let t = line.trim_start();
    if t.starts_with('#') || !t.contains('=') {
        return line.to_string();
    }
    let indent = &line[..line.len() - t.len()];
    let Some((k, v)) = t.split_once('=') else { return line.to_string() };
    let (kk, pad) = (k.trim_end(), &k[k.trim_end().len()..]);
    let old_key = if to_new { kk.to_string() } else { patch_name(map(kk, false), OLD) };
    let new_key = if to_new { key_to(kk, d) } else { old_key.clone() };
    let rule = RULES.contains(&old_key.as_str());
    let value = if rule { fields(v, to_new, d, old_key == "layerrule") } else { v.to_string() };
    // в старом языке значения оставались как есть, кроме полей правил / in the old language the values stay as they are, but for
    // rule fields
    format!("{indent}{new_key}{pad}={value}")
}

pub fn text_to(text: &str, d: Dialect) -> String {
    let mut out: Vec<String> = text.lines().map(|l| line_to(l, d)).collect();
    if d.new_names {
        // убранные опции — закомментировать, чтобы mango не ругался / the removed options: comment them out so mango doesn't complain
        for l in out.iter_mut() {
            let k = l.trim_start().split('=').next().unwrap_or("").trim().to_string();
            if REMOVED.contains(&k.as_str()) {
                *l = format!("# prismshell: убрано в mango 0.19 / removed in mango 0.19: {l}");
            }
        }
    }
    let mut s = out.join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

pub fn text_from(text: &str) -> String {
    let mut s = text.lines().map(line_from).collect::<Vec<_>>().join("\n");
    if text.ends_with('\n') {
        s.push('\n');
    }
    s
}

// ─── чтение и запись конфига mango / reading and writing the mango config ───

pub fn config_path() -> std::path::PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME").filter(|v| !v.is_empty()).map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".config"));
    base.join("mango/config.conf")
}

// конфиг старыми именами, какой бы mango ни стоял / the config in the old names, whatever mango is installed
pub fn read() -> Option<String> {
    std::fs::read_to_string(config_path()).ok().map(|t| text_from(&t))
}

// записать (текст старыми именами) на языке установленного mango / write (a text in the old names) in the installed mango's language
pub fn save(text: &str) -> std::io::Result<()> {
    std::fs::write(config_path(), text_to(text, installed()))
}

// перевести конфиг (и подключённые им файлы) на язык установленного mango; копия — config.conf.before-0.19
// move the config (and the files it sources) to the installed mango's language; a copy goes to config.conf.before-0.19
// mango 0.19 читает значение не длиннее 255 байт (и строку — до 511): длинное правило окна со списком программ
// («app_id:^(a|b|c…)$», такие были в старых дотфайлах) он отбрасывает целиком с ошибкой. Такое правило режем на несколько
// с тем же остальным: каждое — на часть списка (неко, 11.12, фото: «Configuration value exceeds 255 bytes: window_rule=…»)
// mango 0.19 reads a value of at most 255 bytes (and a line of at most 511): a long window rule with a list of programs
// ("app_id:^(a|b|c…)$", old dotfiles had those) is dropped whole with an error. Such a rule is cut into several with the same
// rest, each with a part of the list (neko, 11 Dec, photo)
const MAX_VALUE: usize = 250;

// разбить по разделителю вне скобок / split by a separator outside brackets
fn split_top(s: &str, sep: char) -> Vec<String> {
    let (mut out, mut cur, mut depth, mut esc) = (Vec::new(), String::new(), 0i32, false);
    for c in s.chars() {
        if esc {
            cur.push(c);
            esc = false;
            continue;
        }
        match c {
            '\\' => esc = true,
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            _ if c == sep && depth == 0 => {
                out.push(std::mem::take(&mut cur));
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    out.push(cur);
    out
}

fn split_rule(line: &str) -> Option<Vec<String>> {
    let (key, value) = line.split_once('=')?;
    if value.trim().len() <= 255 || !matches!(key.trim(), "window_rule" | "windowrule" | "layer_rule" | "layerrule") {
        return None;
    }
    let fields = split_top(value.trim(), ',');
    // поле со списком: «app_id:^(a|b)$» / the field with the list: "app_id:^(a|b)$"
    let (idx, name, open, inner, close) = fields.iter().enumerate().find_map(|(i, f)| {
        let (n, v) = f.split_once(':')?;
        if !matches!(n.trim(), "app_id" | "appid" | "title" | "layer_name") {
            return None;
        }
        let v = v.trim();
        let start = v.find('(')?;
        let end = v.rfind(')')?;
        let (pre, post) = (&v[..start], &v[end + 1..]);
        if !matches!(pre, "" | "^") || !matches!(post, "" | "$") {
            return None;
        }
        let inner = &v[start + 1..end];
        (split_top(inner, '|').len() > 1).then(|| (i, n.trim().to_string(), format!("{pre}("), inner.to_string(), format!("){post}")))
    })?;
    let rest = |alts: &str| -> String {
        let mut f = fields.clone();
        f[idx] = format!("{name}:{open}{alts}{close}");
        format!("{}={}", key.trim(), f.join(","))
    };
    let base = rest("").len() - key.trim().len() - 1;
    let mut lines = Vec::new();
    let mut chunk: Vec<String> = Vec::new();
    for alt in split_top(&inner, '|') {
        let len: usize = chunk.iter().map(|a| a.len() + 1).sum::<usize>() + alt.len();
        if !chunk.is_empty() && base + len > MAX_VALUE {
            lines.push(rest(&chunk.join("|")));
            chunk.clear();
        }
        chunk.push(alt);
    }
    if !chunk.is_empty() {
        lines.push(rest(&chunk.join("|")));
    }
    (lines.len() > 1).then_some(lines)
}

pub fn split_long(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for l in text.split_inclusive('\n') {
        let (body, nl) = match l.strip_suffix('\n') { Some(b) => (b, "\n"), None => (l, "") };
        if !body.trim_start().starts_with('#') {
            if let Some(parts) = split_rule(body.trim()) {
                for (i, p) in parts.iter().enumerate() {
                    out.push_str(p);
                    if i + 1 < parts.len() || !nl.is_empty() {
                        out.push('\n');
                    }
                }
                continue;
            }
        }
        out.push_str(body);
        out.push_str(nl);
    }
    out
}

pub fn migrate() -> usize {
    migrate_to(installed())
}

pub fn migrate_to(d: Dialect) -> usize {
    let main = config_path();
    let mut files = vec![main.clone()];
    let dir = main.parent().map(std::path::Path::to_path_buf).unwrap_or_default();
    if let Ok(t) = std::fs::read_to_string(&main) {
        for l in t.lines() {
            let l = l.trim();
            for k in ["source=", "source-optional=", "source_optional="] {
                if let Some(p) = l.strip_prefix(k) {
                    let p = p.trim().replace('~', &std::env::var("HOME").unwrap_or_default());
                    let p = std::path::PathBuf::from(p);
                    files.push(if p.is_absolute() { p } else { dir.join(p) });
                }
            }
        }
    }
    let mut changed = 0;
    for f in files {
        let Ok(text) = std::fs::read_to_string(&f) else { continue };
        let new = split_long(&text_to(&text_from(&text), d));
        if new != text {
            let backup = format!("{}.before-0.19", f.display());
            if !std::path::Path::new(&backup).exists() {
                let _ = std::fs::copy(&f, &backup);
            }
            if std::fs::write(&f, &new).is_ok() {
                changed += text.lines().zip(new.lines()).filter(|(a, b)| a != b).count();
            }
        }
    }
    if changed > 0 {
        eprintln!("prismshell: конфиг mango переведён на язык установленного mango, строк: {changed} (копия — *.before-0.19) / \
            the mango config moved to the installed mango's language, lines: {changed}");
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_window_rule_is_cut_into_short_ones() {
        let apps: Vec<String> = (0..30).map(|i| format!("org\\.example\\.app{i}")).collect();
        let line = format!("window_rule=isfloating:1,app_id:^({})$,width:900,height:600", apps.join("|"));
        assert!(line.len() > 300);
        let out = split_long(&format!("a=1\n{line}\nb=2\n"));
        let rules: Vec<&str> = out.lines().filter(|l| l.starts_with("window_rule=")).collect();
        assert!(rules.len() > 1, "{out}");
        for r in &rules {
            assert!(r.split_once('=').unwrap().1.len() <= 255, "{r}");
            assert!(r.starts_with("window_rule=isfloating:1,app_id:^(") && r.ends_with(")$,width:900,height:600"), "{r}");
        }
        let back: Vec<String> = rules.iter().flat_map(|r| {
            let s = r.find("^(").unwrap() + 2;
            let e = r.find(")$").unwrap();
            r[s..e].split('|').map(String::from).collect::<Vec<_>>()
        }).collect();
        assert_eq!(back, apps);
        assert!(out.starts_with("a=1\n") && out.ends_with("b=2\n"));
        // короткие — как были / short ones stay as they were
        assert_eq!(split_long("window_rule=isfloating:1,app_id:^(a|b)$\n"), "window_rule=isfloating:1,app_id:^(a|b)$\n");
    }

    const NEW: Dialect = Dialect { new_names: true, prism: true, particles: true };

    // правила слоёв шелла переживают перевод туда-обратно как есть / the shell's layer rules survive a round trip as they are
    #[test]
    fn layer_rules_round_trip() {
        for rule in [crate::mangocfg::LAYER_RULE, crate::mangocfg::GLASS_RULE] {
            let on_disk = text_to(&format!("{rule}\n"), NEW);
            eprintln!("disk: {on_disk}");
            assert_eq!(text_from(&on_disk), format!("{rule}\n"));
        }
    }

    // старые строки стекла (и дубли) уходят, остаётся одна новая сразу после общего правила, и она переживает чтение
    // old glass lines (and duplicates) go, one new one stays right after the general rule, and it survives a read
    #[test]
    fn glass_rule_is_cleaned_up() {
        use crate::mangocfg::{GLASS_RULE, LAYER_RULE};
        let old = "layerrule=layer_name:^prismshell-(barpop|notifs|widgets)$,noblur:0,prism_blur:1";
        let disk = text_to(&format!("a=1\n{LAYER_RULE}\n{GLASS_RULE}\n{old}\n{old}\nb=2\n"), NEW);
        let text = text_from(&disk);
        let body = crate::mangocfg::with_glass(&text, true).expect("changes");
        let lines: Vec<&str> = body.lines().collect();
        assert_eq!(lines, ["a=1", LAYER_RULE, GLASS_RULE, "b=2"]);
        // после записи и чтения — уже нечего менять / after a write and a read there's nothing left to change
        assert!(crate::mangocfg::with_glass(&text_from(&text_to(&body, NEW)), true).is_none());
        // выключено — строки нет / off: no line
        assert!(!crate::mangocfg::with_glass(&text, false).unwrap().contains("barpop"));
    }

    #[test]
    fn options_and_rules_go_both_ways() {
        let cases = [
            ("borderpx=3", "border_px=3"),
            ("focuscolor=0xa8c8ff66", "focus_color=0xa8c8ff66"),
            ("gappih = 5", "gap_inner_horizontal = 5"),
            ("windowrule=appid:^mpv$,isfloating:1,width:800", "window_rule=app_id:^mpv$,is_floating:1,width:800"),
            ("layerrule=layer_name:^prismshell-(?!widgets$),noanim:1,noblur:1,noshadow:1",
             "layer_rule=layer_name:^prismshell-(?!widgets$),no_animation:1,no_blur:1,no_shadow:1"),
            ("exec-once=sh -c 'a=1'", "exec_once=sh -c 'a=1'"),
            ("nya_scroller_half=1", "prism_scroller_half=1"),
            ("windowrule=appid:^(foo|bar){1,3}$,isfloating:1", "window_rule=app_id:^(foo|bar){1,3}$,is_floating:1"),
            ("bind=SUPER,q,killclient", "bind=SUPER,q,killclient"),
            ("xkb_rules_layout=us,ru", "xkb_rules_layout=us,ru"),
        ];
        for (old, new) in cases {
            assert_eq!(line_to(old, NEW), new, "to: {old}");
            assert_eq!(line_from(new), old, "from: {new}");
            assert_eq!(line_to(old, OLD), old, "old mango keeps it: {old}");
        }
        // комментарии не трогаем / comments are left alone
        assert_eq!(line_to("# borderpx=3", NEW), "# borderpx=3");
        // nya_ в старом mango остаётся / nya_ stays in the old mango
        assert_eq!(line_to("nya_live_drag=1", Dialect { new_names: true, prism: false, particles: false }), "nya_live_drag=1");
    }

    #[test]
    fn removed_options_are_commented_out() {
        let t = text_to("borderpx=2\ndrag_tile_small=1\n", NEW);
        assert_eq!(t, "border_px=2\n# prismshell: убрано в mango 0.19 / removed in mango 0.19: drag_tile_small=1\n");
    }

    #[test]
    fn the_table_has_no_collisions() {
        for (i, (o, n)) in RENAMED.iter().enumerate() {
            assert!(RENAMED.iter().skip(i + 1).all(|(o2, _)| o2 != o), "{o} twice");
            assert_ne!(o, n);
        }
    }
}
