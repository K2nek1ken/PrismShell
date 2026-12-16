// свои шрифты (assets/fonts) встроены в шелл и при запуске сами ставятся в ~/.local/share/fonts/prismshell — ставить руками не
// нужно. Файл переписывается, только если отличается (новая версия шелла привезла новый шрифт)
// our own fonts (assets/fonts) are built into the shell and install themselves into ~/.local/share/fonts/prismshell at start,
// no manual install needed. A file is only rewritten when it differs (a new shell version brought a new font)

const FILES: &[(&str, &[u8])] = &[
    // PrismFont — шрифт неко (14.12) и единственный шрифт шелла с 21-го архива: переменный (wght 100–900), Nunito с недостающим
    // из Roboto и значками Nerd Fonts; прямой и курсив
    // PrismFont, neko's own font (14 Dec) and the shell's only font since archive 21: variable (wght 100–900), Nunito with the
    // missing glyphs from Roboto and Nerd Fonts icons; upright and italic
    ("PrismFont-VF.ttf", include_bytes!("../assets/fonts/PrismFont-VF.ttf")),
    ("PrismFont-Italic-VF.ttf", include_bytes!("../assets/fonts/PrismFont-Italic-VF.ttf")),
    // Prismspace Type — моноширинная машинка со значками Nerd Fonts: для мини-консоли и kitty (там нужны ровные столбцы)
    // Prismspace Type, a monospace typewriter with Nerd Fonts icons: for the mini console and kitty (they need even columns)
    ("PrismspaceType-Regular.ttf", include_bytes!("../assets/fonts/PrismspaceType-Regular.ttf")),
    ("PrismspaceType-Bold.ttf", include_bytes!("../assets/fonts/PrismspaceType-Bold.ttf")),
];

// тот же ли файл: длина уже совпала, сверяем начало и конец по 64 КБ — шрифты в мегабайты не перечитываются целиком на
// каждом запуске (у шрифта таблицы и их контрольные суммы — в начале, другая версия там и отличится)
// whether it's the same file: the length already matched, compare 64 KB at the start and the end, so multi-megabyte fonts
// aren't read whole on every start (a font's table directory and checksums sit at the start, another version differs there)
fn same_ends(path: &std::path::Path, bytes: &[u8]) -> bool {
    use std::io::{Read, Seek, SeekFrom};
    const PART: usize = 64 << 10;
    let Ok(mut f) = std::fs::File::open(path) else { return false };
    let head = &bytes[..bytes.len().min(PART)];
    let tail = &bytes[bytes.len().saturating_sub(PART)..];
    let mut buf = vec![0u8; head.len()];
    if f.read_exact(&mut buf).is_err() || buf != head {
        return false;
    }
    let mut buf = vec![0u8; tail.len()];
    f.seek(SeekFrom::End(-(tail.len() as i64))).is_ok() && f.read_exact(&mut buf).is_ok() && buf == tail
}

pub fn ensure() {
    let dir = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share/fonts/prismshell");
    let mut changed = false;
    for (name, bytes) in FILES {
        let path = dir.join(name);
        let same = std::fs::metadata(&path).is_ok_and(|m| m.len() == bytes.len() as u64) && same_ends(&path, bytes);
        if same {
            continue;
        }
        if std::fs::create_dir_all(&dir).is_ok() && std::fs::write(&path, bytes).is_ok() {
            changed = true;
        }
    }
    // файлы, которых в шелле больше нет (старые версии), убираем, чтобы fontconfig их не находил
    // files the shell no longer ships (old versions) are removed so fontconfig doesn't find them
    if let Ok(list) = std::fs::read_dir(&dir) {
        for e in list.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if !FILES.iter().any(|(n, _)| *n == name) && std::fs::remove_file(e.path()).is_ok() {
                changed = true;
            }
        }
    }
    if changed {
        // до первого окна: fontconfig должен уже знать о шрифте / before the first window: fontconfig must already know the font
        let _ = std::process::Command::new("fc-cache").arg("-f").arg(&dir).status();
        eprintln!("prismshell: шрифты шелла поставлены / the shell's fonts are installed");
    }
}
