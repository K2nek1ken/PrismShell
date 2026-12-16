// заглушка вместо значка — для программ, у которых своего значка нет. Раньше это была дискета (ниже — её старое описание; сама
// дискета заменена тихим квадратом с буквой 15.12). Было: дискета вместо значка — для программ, у которых своего значка нет (концепт неко: система — пластик картриджей и дискет).
// 3,5-дюймовая дискета, как 💾: срезанный угол справа сверху, шторка со щелью, наклейка, на которой подписана программа.
// Плоская, в цветах системы, как кассета: без градиентов, теней и бликов (неко: «они пока что в максимализме»). Пластик — один
// из трёх акцентов системы по хэшу названия, так что у программы он всегда один и тот же, а у соседей чаще разный. На маленьком
// значке на наклейке помещаются буквы, на большом — название целиком.
// a floppy instead of an icon, for programs that have none of their own (neko's concept: the system is cartridge and floppy
// plastic). A 3.5-inch floppy like 💾: a cut corner at the top right, a shutter with a slot, a label with the program's name.
// Flat, in the system's colours, like the cassette: no gradients, shadows or highlights (neko: "they're still maximalist"). The
// plastic is one of the system's three accents by a hash of the name, so a program always has the same one and neighbours
// usually differ. On a small icon the label fits letters, on a big one the whole name.

use amane::{Center, Rectangle};

use crate::ui::label;

fn hash(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.to_lowercase().bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

// имя для наклейки: без «.exe», версий и значков — «Minecraft* 1.12.2» станет «Minecraft»
// the name for the label: without ".exe", versions and symbols: "Minecraft* 1.12.2" becomes "Minecraft"
pub fn clean_name(raw: &str) -> String {
    let s = raw.trim();
    let s = s.strip_suffix(".exe").or_else(|| s.strip_suffix(".EXE")).unwrap_or(s);
    // пометки в скобках («osu! (stable)») — не часть имени / notes in brackets ("osu! (stable)") aren't part of the name
    let mut plain = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth -= 1,
            c if depth == 0 => plain.push(c),
            _ => {}
        }
    }
    let s = plain.trim();
    // reverse-DNS (org.prismlauncher.PrismLauncher) — последняя часть / reverse-DNS: the last part
    let s = if s.matches('.').count() >= 2 && !s.contains(' ') { s.rsplit('.').next().unwrap_or(s) } else { s };
    let words: Vec<&str> = s.split(|c: char| c.is_whitespace() || c == '_' || c == '-')
        .filter(|w| !w.is_empty() && w.chars().any(|c| c.is_alphabetic()))
        .collect();
    let out: Vec<String> = words.iter().map(|w| w.chars().filter(|c| c.is_alphanumeric() || *c == '!' || *c == '\'').collect::<String>())
        .filter(|w| !w.is_empty()).take(3).collect();
    if out.is_empty() { s.to_string() } else { out.join(" ") }
}



// заглушка значка размером s×s (неко, 15.12: дискеты «выделяются слишком сильно… две буквы выглядят неестественно»): мягкий
// скруглённый квадрат в приглушённом тоне одного из трёх акцентов (по хэшу названия — у программы всегда один и тот же) и одна
// заглавная буква. Тихо, как остальной шелл; имя модуля осталось от дискет
// a placeholder icon s×s (neko, 15 Dec: floppies "stand out too much… two letters look unnatural"): a soft rounded square in a
// muted tone of one of the three accents (by a hash of the name, so a program always gets the same one) and one capital letter.
// Quiet like the rest of the shell; the module's name is left over from the floppies
pub fn floppy(name: &str, s: f32) -> Rectangle {
    let th = <crate::theme::Theme as amane::Service>::read();
    let name = clean_name(name);
    let pick = hash(&name) % 3;
    let tone = |l: f32, k: f32| match pick {
        0 => th.tone(l, k),
        1 => th.tone2(l, k),
        _ => th.tone3(l, k),
    };
    let dark = !crate::theme::light();
    let (back, ink) = if dark { (tone(0.26, 0.45), tone(0.84, 0.55)) } else { (tone(0.86, 0.45), tone(0.3, 0.6)) };
    drop(th);
    let letter: String = name.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().collect()).unwrap_or_else(|| "·".into());
    Rectangle::new().width(s).height(s).radius(amane::Own((s * 0.3).round().max(2.0))).fill(back)
        .align_child(Center, Center)
        .child(label(letter, (s * 0.46).max(7.0), ink).weight(amane::Weight::Bold))
}
