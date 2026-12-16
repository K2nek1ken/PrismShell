// недавние файлы программы — из ~/.local/share/recently-used.xbel (его пишут GTK, Qt/KDE и многие другие): какие файлы и
// какой программой открывали. Для меню на панели задач и в меню приложений: «недавние файлы ▸» открывает файл той же программой
// a program's recent files from ~/.local/share/recently-used.xbel (written by GTK, Qt/KDE and many others): which files were
// opened with which program. For the taskbar and app menu: "recent files ▸" opens the file with the same program

#[derive(Clone, Debug, PartialEq)]
pub struct Recent {
    pub path: String,
    pub name: String,
    // команда из закладки ('okular %u'), если есть / the command from the bookmark ('okular %u'), if any
    pub exec: Option<String>,
    modified: String,
}

fn file() -> std::path::PathBuf {
    let base = std::env::var("XDG_DATA_HOME").ok().filter(|v| !v.is_empty())
        .unwrap_or_else(|| format!("{}/.local/share", std::env::var("HOME").unwrap_or_default()));
    std::path::PathBuf::from(base).join("recently-used.xbel")
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let start = tag.find(&key)? + key.len();
    let end = tag[start..].find('"')? + start;
    Some(unescape(&tag[start..end]))
}

fn unescape(s: &str) -> String {
    s.replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&")
}

// file:///home/n/%D0%BA.txt → /home/n/к.txt; не file:// — нет / not file:// — none
fn path_of(href: &str) -> Option<String> {
    let rest = href.strip_prefix("file://")?;
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            // байтами, а не срезом строки: после «%» может стоять буква не из ASCII, и срез посреди неё — паника
            // as bytes, not a string slice: a non-ASCII letter may follow "%", and slicing through it panics
            if let Some(b) = std::str::from_utf8(&bytes[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(b);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

// имена, под которыми программа может быть записана: имя, id, его хвост, исполняемый файл, класс окна (всё строчными)
// the names a program may be recorded under: name, id, its tail, executable, window class (all lowercase)
pub fn names_of(a: &amane::DesktopApp) -> Vec<String> {
    let mut v = vec![a.name().to_lowercase(), a.id().to_lowercase()];
    if let Some(tail) = a.id().rsplit('.').next() {
        v.push(tail.to_lowercase());
    }
    if let Some(bin) = exec_words(a.exec()).first() {
        v.push(bin.rsplit('/').next().unwrap_or(bin).to_lowercase());
    }
    if let Some(w) = a.wm_class() {
        v.push(w.to_lowercase());
    }
    v.retain(|s| !s.is_empty());
    v
}

// разобрать текст файла: файлы, открытые программой с одним из имён, свежие первыми, не больше n
// parse the file's text: files opened by a program with one of the names, newest first, at most n
pub fn parse(text: &str, names: &[String], n: usize) -> Vec<Recent> {
    let mut found: Vec<Recent> = Vec::new();
    for chunk in text.split("<bookmark ").skip(1) {
        let head_end = chunk.find('>').unwrap_or(chunk.len());
        let head = format!(" {}", &chunk[..head_end]);
        let Some(path) = attr(&head, "href").and_then(|h| path_of(&h)) else { continue };
        let body = chunk.split("</bookmark>").next().unwrap_or("");
        for app in body.split("<bookmark:application ").skip(1) {
            let tag = format!(" {}", app.split('>').next().unwrap_or(""));
            let name = attr(&tag, "name").unwrap_or_default().to_lowercase();
            let exec = attr(&tag, "exec").map(|e| e.trim().trim_matches('\'').to_string());
            let bin = exec.as_deref().and_then(|e| exec_words(e).into_iter().next()).map(|b| b.rsplit('/').next().unwrap_or(&b).to_lowercase());
            if names.iter().any(|x| *x == name || bin.as_deref() == Some(x.as_str())) {
                let modified = attr(&tag, "modified").or_else(|| attr(&head, "modified")).unwrap_or_default();
                let file_name = path.rsplit('/').next().unwrap_or(&path).to_string();
                found.push(Recent { path: path.clone(), name: file_name, exec, modified });
                break;
            }
        }
    }
    // время в ISO 8601 сортируется как строка / ISO 8601 times sort as strings
    found.sort_by(|a, b| b.modified.cmp(&a.modified));
    found.dedup_by(|a, b| a.path == b.path);
    found.truncate(n);
    found
}

// недавние файлы программы, которые ещё лежат на месте / a program's recent files that are still there
pub fn of(a: &amane::DesktopApp, n: usize) -> Vec<Recent> {
    let Ok(text) = std::fs::read_to_string(file()) else { return Vec::new() };
    let mut v = parse(&text, &names_of(a), n * 3);
    v.retain(|r| std::path::Path::new(&r.path).exists());
    v.truncate(n);
    v
}

// открыть той же программой: команда закладки с подставленным файлом, иначе команда программы + файл
// open with the same program: the bookmark's command with the file put in, else the program's command + the file
pub fn command(r: &Recent, app_exec: &str) -> Vec<String> {
    let uri = format!("file://{}", r.path.split('/').map(|p| p.replace('%', "%25").replace(' ', "%20")).collect::<Vec<_>>().join("/"));
    let base = r.exec.clone().unwrap_or_else(|| app_exec.to_string());
    let mut put = false;
    let mut args: Vec<String> = Vec::new();
    // prismshell: слова — по правилам Exec из .desktop (кавычки), а не по пробелам: «sh "…/archive-open.sh" %U» отдавал sh путь
    // вместе с кавычками (неко: «sh: "…/archive-open.sh": No such file») / words by the .desktop Exec rules (quotes), not by
    // spaces: «sh "…/archive-open.sh" %U» handed sh the path with its quotes
    for word in exec_words(&base) {
        match word.as_str() {
            "%u" | "%U" => { args.push(uri.clone()); put = true; }
            "%f" | "%F" => { args.push(r.path.clone()); put = true; }
            w if w.starts_with('%') && w.len() == 2 => {}
            _ => args.push(word),
        }
    }
    if !put {
        args.push(r.path.clone());
    }
    args
}

// слова строки Exec по спецификации .desktop: пробелы делят, в "двойных кавычках" — одно слово, внутри \" \` \$ \\ — сам знак;
// 'одинарные' понимаем тоже (их пишут, хоть спецификация и не велит)
// the words of an Exec line per the .desktop spec: spaces split, "double quotes" make one word, inside them \" \` \$ \\ give the
// sign itself; 'single' ones are understood too (people write them, though the spec says not to)
pub fn exec_words(exec: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut any = false;
    let mut quote: Option<char> = None;
    let mut it = exec.chars().peekable();
    while let Some(ch) = it.next() {
        match (quote, ch) {
            (None, c) if c.is_whitespace() => {
                if any {
                    out.push(std::mem::take(&mut cur));
                    any = false;
                }
            }
            (None, '"') | (None, '\'') => {
                quote = Some(ch);
                any = true;
            }
            (Some(q), c) if c == q => quote = None,
            (Some('"'), '\\') => {
                if let Some(&n) = it.peek() {
                    if matches!(n, '"' | '`' | '$' | '\\') {
                        cur.push(n);
                        it.next();
                        continue;
                    }
                }
                cur.push('\\');
            }
            (_, c) => {
                cur.push(c);
                any = true;
            }
        }
    }
    if any {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_words_follow_the_desktop_quoting() {
        assert_eq!(exec_words(r#"sh "$HOME/a b/x.sh" %U"#), vec!["sh", "$HOME/a b/x.sh", "%U"]);
        assert_eq!(exec_words(r#"app --t="a \"q\" b" -x"#), vec!["app", r#"--t=a "q" b"#, "-x"]);
        assert_eq!(exec_words("okular  %u"), vec!["okular", "%u"]);
        assert_eq!(exec_words(r#"x """#), vec!["x", ""]);
    }

    const XBEL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<xbel version="1.0" xmlns:bookmark="http://www.freedesktop.org/standards/desktop-bookmarks">
  <bookmark href="file:///home/n/%D0%BA%D0%BD%D0%B8%D0%B3%D0%B0.pdf" added="2026-01-01T10:00:00Z" modified="2026-01-02T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications>
      <bookmark:application name="Okular" exec="&apos;okular %u&apos;" modified="2026-01-02T10:00:00Z" count="1"/>
    </bookmark:applications></metadata></info>
  </bookmark>
  <bookmark href="file:///home/n/new.pdf" added="2026-02-01T10:00:00Z" modified="2026-02-01T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications>
      <bookmark:application name="okular" exec="&apos;okular %u&apos;" modified="2026-02-01T10:00:00Z" count="1"/>
    </bookmark:applications></metadata></info>
  </bookmark>
  <bookmark href="file:///home/n/pic.png" added="2026-03-01T10:00:00Z" modified="2026-03-01T10:00:00Z">
    <info><metadata owner="http://freedesktop.org"><bookmark:applications>
      <bookmark:application name="Loupe" exec="&apos;loupe %u&apos;" modified="2026-03-01T10:00:00Z" count="1"/>
    </bookmark:applications></metadata></info>
  </bookmark>
</xbel>"#;

    #[test]
    fn files_of_one_program_newest_first() {
        let v = parse(XBEL, &[String::from("okular")], 8);
        let names: Vec<&str> = v.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["new.pdf", "книга.pdf"]);
        assert_eq!(v[1].path, "/home/n/книга.pdf");
        assert_eq!(v[0].exec.as_deref(), Some("okular %u"));
    }

    #[test]
    fn the_file_goes_into_the_command() {
        let r = Recent { path: String::from("/home/n/a b.pdf"), name: String::from("a b.pdf"), exec: Some(String::from("okular %u")), modified: String::new() };
        assert_eq!(command(&r, "x"), ["okular", "file:///home/n/a%20b.pdf"]);
        let r = Recent { exec: None, ..r };
        assert_eq!(command(&r, "loupe"), ["loupe", "/home/n/a b.pdf"]);
    }
}
