// Текст трека для «Музыки» (неко, 13.11): ищем сам, по очереди — свой кэш, .lrc рядом с треком, текст внутри файла (теги), LRCLIB
// (открытый сервис с синхронными строками), а если нигде нет — Genius (неко, 14.11: «в приоритете lrclib, ибо он умеет в
// караоке, но как запасной вариант гениус хорош»). Не нашлось точно — ищем без разницы регистра, потом без текста в скобках
// (неко: «главное — сверять без разницы регистра, если изначально не нашлось, а также без текста в скобках»). У Genius в API
// самого текста нет: API находит песню (ключ неко — по умолчанию, свой можно вписать в настройках, geniusToken), а текст берётся
// со страницы песни, как делает lyricsgenius: блоки data-lyrics-container, без заголовков частей вида [Припев]. Текст Genius
// без времени — показывается простыми строками. Musixmatch без платного ключа честно не достать, его нет.
// Синхронный текст подсвечивает текущую строку и едет за песней; щелчок по строке — перемотка к ней.
// A track's lyrics for "Music" (neko, 13 Nov): we look ourselves, in turn: our cache, an .lrc next to the track, the lyrics inside
// the file (tags), LRCLIB (an open service with synced lines), and if none has it, Genius (neko, 14 Nov: "lrclib first, since it
// does karaoke, but Genius is good as a fallback"). No exact hit: search ignoring case, then without the text in brackets (neko:
// "the main thing is to match ignoring case if nothing was found at first, and also without the text in brackets"). Genius's API
// has no lyrics itself: the API finds the song (neko's key by default, your own can go in the settings, geniusToken) and the
// lyrics come from the song page, the way lyricsgenius does it: the data-lyrics-container blocks, without part headers like
// [Chorus]. Genius lyrics have no timing and show as plain lines. Musixmatch can't honestly be had without a paid key, so it's not
// here. Synced lyrics light up the current line and ride along with the song; a click on a line seeks to it.

use std::path::PathBuf;
use std::time::Duration;

use amane::{Center, Column, Padding, Parent, Pointer, Rectangle, ScrollArea, Service, Widget, children};
use md5::Digest;
use serde_json::Value;

use crate::l10n::t;
use crate::mpd::Track;
use crate::sys::{self, bg};
use crate::theme::Theme;
use crate::ui::label;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State {
    #[default]
    Idle,
    Loading,
    Found,
    Missing,
}

#[derive(Default)]
pub struct Lyrics {
    pub file: String,
    pub state: State,
    // строки: время (для синхронного) и текст / the lines: the time (for synced) and the text
    pub lines: Vec<(Option<f32>, String)>,
    pub source: String,
}

impl Service for Lyrics {
    fn new() -> Self {
        Lyrics::default()
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }

    fn update(&mut self) -> bool {
        false
    }
}

fn demo() -> Option<String> {
    std::env::var("PRISM_DEMO_LYRICS").ok().filter(|v| !v.is_empty())
}

// трек сменился — искать текст (один раз на трек) / the track changed: look for the lyrics (once per track)
pub fn want(tr: &Track, duration: f32) {
    if tr.file.is_empty() || Lyrics::read().file == tr.file {
        return;
    }
    {
        let mut l = Lyrics::write();
        l.file = tr.file.clone();
        l.state = State::Loading;
        l.lines.clear();
        l.source.clear();
    }
    if let Some(d) = demo() {
        if d != "loading" {
            // выдуманные строки для снимков — не настоящая песня / made-up lines for screenshots, not a real song
            let lines = ["кассета крутится, ночь тиха", "чай остывает на краю стола", "свет от экрана — как от луны",
                "строчка за строчкой, всё как в кино", "и музыка знает, куда нам идти", "лишь бы не кончилась эта сторона"];
            let mut l = Lyrics::write();
            l.lines = lines.iter().enumerate().map(|(i, s)| (Some(60.0 + i as f32 * 8.0), s.to_string())).collect();
            l.state = State::Found;
            l.source = "LRCLIB".into();
        }
        return;
    }
    let (tr, du) = (tr.clone(), duration);
    bg(move || {
        let found = fetch(&tr, du);
        let mut l = Lyrics::write();
        if l.file != tr.file {
            return;
        }
        match found {
            Some((text, source)) => {
                l.lines = parse(&text);
                l.state = if l.lines.is_empty() { State::Missing } else { State::Found };
                l.source = source;
            }
            None => l.state = State::Missing,
        }
    });
}

// искать заново (кэш не трогаем, только этот трек) / look again (the cache is left alone, just this track)
pub fn retry() {
    Lyrics::write().file.clear();
}

fn cache_path(tr: &Track) -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    let key = format!("{}|{}", norm(&tr.artist), norm(&tr.title));
    let hex: String = md5::Md5::digest(key.as_bytes()).iter().take(10).map(|b| format!("{b:02x}")).collect();
    PathBuf::from(format!("{home}/.cache/prismshell/lyrics/{hex}.lrc"))
}

// сравнение: без регистра и лишних пробелов / comparing: no case and no extra spaces
fn norm(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

// без текста в скобках: «Song (Remastered 2011) [Live]» → «song» / without the text in brackets
fn bare(s: &str) -> String {
    let mut out = String::new();
    let mut depth = 0;
    for c in s.chars() {
        match c {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = (depth - 1).max(0),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    // и хвосты вида « - Remastered» / and tails like " - Remastered"
    let out = out.split(" - ").next().unwrap_or(&out).to_string();
    norm(&out)
}

fn fetch(tr: &Track, du: f32) -> Option<(String, String)> {
    let cache = cache_path(tr);
    if let Ok(t) = std::fs::read_to_string(&cache) {
        return Some((t, t_cache()));
    }
    let found = local_lrc(tr).map(|t| (t, "LRC".to_string()))
        .or_else(|| embedded(tr).map(|t| (t, t_tags())))
        .or_else(|| lrclib(tr, du).map(|t| (t, "LRCLIB".to_string())))
        .or_else(|| genius(tr).map(|t| (t, "Genius".to_string())));
    if let Some((text, src)) = &found {
        if src == "LRCLIB" || src == "Genius" {
            let _ = std::fs::create_dir_all(cache.parent().unwrap_or(&cache));
            let _ = std::fs::write(&cache, text);
        }
    }
    found
}

fn t_cache() -> String {
    t("сохранённый").to_string()
}

fn t_tags() -> String {
    t("из файла").to_string()
}

// .lrc рядом с треком (то же имя) / an .lrc next to the track (the same name)
fn local_lrc(tr: &Track) -> Option<String> {
    let full = crate::mpd::music_dir().join(&tr.file);
    let lrc = full.with_extension("lrc");
    std::fs::read_to_string(lrc).ok().filter(|t| !t.trim().is_empty())
}

// текст в тегах файла (LYRICS, UNSYNCEDLYRICS…) через ffprobe / the lyrics in the file's tags via ffprobe
fn embedded(tr: &Track) -> Option<String> {
    let full = crate::mpd::music_dir().join(&tr.file);
    let o = sys::run(&["ffprobe", "-v", "quiet", "-show_entries", "format_tags:stream_tags", "-of", "json", &full.to_string_lossy()]);
    let v: Value = serde_json::from_str(&o.out).ok()?;
    let mut tags: Vec<&serde_json::Map<String, Value>> = Vec::new();
    if let Some(m) = v.pointer("/format/tags").and_then(Value::as_object) {
        tags.push(m);
    }
    for s in v.get("streams").and_then(Value::as_array).into_iter().flatten() {
        if let Some(m) = s.get("tags").and_then(Value::as_object) {
            tags.push(m);
        }
    }
    tags.iter().flat_map(|m| m.iter()).find(|(k, val)| k.to_lowercase().contains("lyric") && val.as_str().is_some_and(|s| s.trim().len() > 10))
        .and_then(|(_, val)| val.as_str().map(String::from))
}

fn curl_json(url: &str, params: &[(&str, String)]) -> Option<Value> {
    let mut args: Vec<String> = vec!["curl".into(), "-fsSL".into(), "-m".into(), "8".into(), "-G".into(),
        "-A".into(), "prismshell (https://github.com/neko/prismshell-rs)".into(), url.into()];
    for (k, v) in params {
        args.push("--data-urlencode".into());
        args.push(format!("{k}={v}"));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = sys::run(&refs);
    if !o.ok {
        return None;
    }
    serde_json::from_str(&o.out).ok()
}

fn take(v: &Value) -> Option<String> {
    v.get("syncedLyrics").and_then(Value::as_str).filter(|s| !s.trim().is_empty())
        .or_else(|| v.get("plainLyrics").and_then(Value::as_str).filter(|s| !s.trim().is_empty()))
        .map(String::from)
}

// LRCLIB: точно → поиск без регистра → поиск без скобок / LRCLIB: exact → search ignoring case → search without brackets
fn lrclib(tr: &Track, du: f32) -> Option<String> {
    if tr.title.is_empty() {
        return None;
    }
    let mut p = vec![("track_name", tr.title.clone()), ("artist_name", tr.artist.clone())];
    if !tr.album.is_empty() {
        p.push(("album_name", tr.album.clone()));
    }
    if du > 0.0 {
        p.push(("duration", format!("{}", du.round() as i64)));
    }
    if let Some(t) = curl_json("https://lrclib.net/api/get", &p).as_ref().and_then(take) {
        return Some(t);
    }
    // поиск: сначала как есть, потом без скобок; совпадение — без регистра / search: as is, then without brackets; a match
    // ignores case
    let pick = |list: &Value, title: &str, strict: bool| -> Option<String> {
        let arr = list.as_array()?;
        let best = arr.iter().filter(|x| {
            let name = x.get("trackName").and_then(Value::as_str).unwrap_or("");
            let artist = x.get("artistName").and_then(Value::as_str).unwrap_or("");
            let title_ok = if strict { norm(name) == norm(title) } else { bare(name) == bare(title) };
            let a = norm(artist);
            let b = norm(&tr.artist);
            title_ok && (b.is_empty() || a.contains(&b) || b.contains(&a))
        }).min_by_key(|x| {
            // ближе по длительности — лучше; с синхронным текстом — ещё лучше / closer in length is better; synced is better still
            let d = x.get("duration").and_then(Value::as_f64).unwrap_or(0.0) as f32;
            let synced = x.get("syncedLyrics").and_then(Value::as_str).is_some_and(|s| !s.is_empty());
            ((d - du).abs() as i64) + if synced { 0 } else { 30 }
        })?;
        take(best)
    };
    let list = curl_json("https://lrclib.net/api/search", &[("track_name", tr.title.clone()), ("artist_name", tr.artist.clone())]);
    if let Some(t) = list.as_ref().and_then(|l| pick(l, &tr.title, true)) {
        return Some(t);
    }
    if let Some(t) = list.as_ref().and_then(|l| pick(l, &tr.title, false)) {
        return Some(t);
    }
    let b = bare(&tr.title);
    if b != norm(&tr.title) && !b.is_empty() {
        let list = curl_json("https://lrclib.net/api/search", &[("track_name", b.clone()), ("artist_name", tr.artist.clone())]);
        if let Some(t) = list.as_ref().and_then(|l| pick(l, &b, false)) {
            return Some(t);
        }
    }
    let list = curl_json("https://lrclib.net/api/search", &[("q", format!("{} {}", tr.artist, b))]);
    list.as_ref().and_then(|l| pick(l, &tr.title, false))
}

// ─── Genius ───

// ключ неко: «он по сути ни на что не влияет, так что можем оставить в открытом доступе»; свой — в настройках (geniusToken)
// neko's key: "it doesn't really affect anything, so we can leave it public"; your own goes in the settings (geniusToken)
const GENIUS_TOKEN: &str = "MjpqVwwtnSGIYcQ6tSO802cA88ctrL3aHdDKYzwkx1LUbL5UG1P3CyCa5S_NMLn5";

fn genius(tr: &Track) -> Option<String> {
    if tr.title.is_empty() || crate::theme::setting_value("lyricsGenius").and_then(|v| v.as_bool()) == Some(false) {
        return None;
    }
    let own = crate::theme::setting_value("geniusToken").and_then(|v| v.as_str().map(str::trim).map(String::from)).filter(|t| !t.is_empty());
    let token = own.unwrap_or_else(|| GENIUS_TOKEN.to_string());
    let search = |q: String| -> Option<Value> {
        let auth = format!("Authorization: Bearer {token}");
        let o = sys::run(&["curl", "-fsSL", "-m", "8", "-G", "-H", &auth, "https://api.genius.com/search", "--data-urlencode", &format!("q={q}")]);
        if !o.ok {
            return None;
        }
        serde_json::from_str(&o.out).ok()
    };
    // совпадение: название без регистра (или без скобок), исполнитель — одно в другом / a match: the title ignoring case (or
    // without brackets), the artist one inside the other
    let pick = |v: &Value, strict: bool| -> Option<String> {
        let hits = v.pointer("/response/hits")?.as_array()?;
        hits.iter().filter_map(|h| h.get("result")).find(|r| {
            let name = r.get("title").and_then(Value::as_str).unwrap_or("");
            let artist = r.pointer("/primary_artist/name").and_then(Value::as_str).unwrap_or("");
            let title_ok = if strict { norm(name) == norm(&tr.title) } else { bare(name) == bare(&tr.title) };
            let (a, b) = (norm(artist), norm(&tr.artist));
            title_ok && (b.is_empty() || a.contains(&b) || b.contains(&a))
        }).and_then(|r| r.get("url").and_then(Value::as_str).map(String::from))
    };
    let v = search(format!("{} {}", tr.artist, tr.title))?;
    let url = pick(&v, true).or_else(|| pick(&v, false)).or_else(|| {
        let b = bare(&tr.title);
        (b != norm(&tr.title)).then(|| search(format!("{} {b}", tr.artist))).flatten().and_then(|v| pick(&v, false))
    })?;
    // только страницы самого Genius / only Genius's own pages
    if !url.starts_with("https://genius.com/") {
        return None;
    }
    let o = sys::run(&["curl", "-fsSL", "-m", "10", "-A", "Mozilla/5.0 (X11; Linux x86_64) prismshell", &url]);
    if !o.ok {
        return None;
    }
    let text = genius_text(&o.out);
    (text.trim().len() > 10).then_some(text)
}

// текст со страницы Genius: блоки data-lyrics-container (их несколько), <br> — перевод строки, теги и служебные вставки
// (data-exclude-from-selection: «N участников», «Перевод») — прочь, заголовки частей [Куплет 1] — прочь
// the lyrics from a Genius page: the data-lyrics-container blocks (several), <br> is a line break, tags and service inserts
// (data-exclude-from-selection: "N contributors", "Translations") go, part headers [Verse 1] go
fn genius_text(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find("data-lyrics-container=\"true\"") {
        // начало тега этого блока и его конец (с учётом вложенных div) / this block's tag start and its end (nested divs counted)
        let after = &rest[i..];
        let Some(gt) = after.find('>') else { break };
        let body = &after[gt + 1..];
        let end = closing_div(body).unwrap_or(body.len());
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&inner_text(&body[..end]));
        rest = &body[end..];
    }
    let lines: Vec<String> = out.lines().map(str::trim)
        .filter(|l| !(l.starts_with('[') && l.ends_with(']')))
        .map(String::from).collect();
    // не больше одной пустой строки подряд, без пустых по краям / at most one blank line in a row, none at the edges
    let mut text = String::new();
    let mut blank = true;
    for l in lines {
        if l.is_empty() {
            if !blank {
                text.push('\n');
            }
            blank = true;
        } else {
            text.push_str(&l);
            text.push('\n');
            blank = false;
        }
    }
    text.trim().to_string()
}

// где закрывается div, открытый перед s / where the div opened before s closes
fn closing_div(s: &str) -> Option<usize> {
    let mut depth = 1;
    let mut i = 0;
    while i < s.len() {
        let r = &s[i..];
        if r.starts_with("<div") {
            depth += 1;
        } else if r.starts_with("</div") {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
        i += r.chars().next().map_or(1, char::len_utf8);
    }
    None
}

fn inner_text(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        let r = &s[i..];
        if r.starts_with('<') {
            let end = r.find('>').map_or(r.len(), |e| e + 1);
            let tag = &r[..end];
            if tag.starts_with("<br") {
                out.push('\n');
            } else if tag.contains("data-exclude-from-selection") && !tag.ends_with("/>") {
                // служебная вставка целиком / the whole service insert
                let name: String = tag[1..].chars().take_while(|c| c.is_ascii_alphanumeric()).collect();
                let skip = if name == "div" { closing_div(&r[end..]).map(|e| end + e) } else { r.find(&format!("</{name}")).map(|e| e) };
                i += skip.unwrap_or(end);
                continue;
            }
            i += end;
            continue;
        }
        if r.starts_with('&') {
            if let Some(semi) = r[..r.len().min(10)].find(';') {
                if let Some(c) = entity(&r[1..semi]) {
                    out.push(c);
                    i += semi + 1;
                    continue;
                }
            }
        }
        let c = r.chars().next().unwrap_or(' ');
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn entity(e: &str) -> Option<char> {
    match e {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        "nbsp" => Some(' '),
        _ => {
            let n = e.strip_prefix('#')?;
            let code = if let Some(h) = n.strip_prefix('x').or_else(|| n.strip_prefix('X')) { u32::from_str_radix(h, 16).ok()? } else { n.parse().ok()? };
            char::from_u32(code)
        }
    }
}

// LRC: [мм:сс.сс]строка (меток может быть несколько); без меток — просто строки / LRC: [mm:ss.ss]line (several stamps
// possible); no stamps means plain lines
pub fn parse(text: &str) -> Vec<(Option<f32>, String)> {
    let mut out: Vec<(Option<f32>, String)> = Vec::new();
    let mut synced = false;
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut stamps: Vec<f32> = Vec::new();
        while let Some(r) = rest.strip_prefix('[') {
            let Some(end) = r.find(']') else { break };
            let tag = &r[..end];
            let mut it = tag.split(':');
            match (it.next().and_then(|m| m.trim().parse::<f32>().ok()), it.next().and_then(|s| s.trim().parse::<f32>().ok())) {
                (Some(m), Some(s)) => stamps.push(m * 60.0 + s),
                // [ar:…], [ti:…] — служебные / service tags
                _ => {}
            }
            rest = r[end + 1..].trim();
        }
        if !stamps.is_empty() {
            synced = true;
            for s in stamps {
                out.push((Some(s), rest.to_string()));
            }
        } else if !raw.trim_start().starts_with('[') {
            out.push((None, rest.to_string()));
        }
    }
    if synced {
        out.retain(|(t, _)| t.is_some());
        out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    }
    // пустые строки по краям — прочь / empty lines at the ends go
    while out.first().is_some_and(|(_, s)| s.is_empty()) {
        out.remove(0);
    }
    while out.last().is_some_and(|(_, s)| s.is_empty()) {
        out.pop();
    }
    out
}

thread_local! {
    // где сейчас прокрутка синхронного текста (плавно догоняет нужную) / where the synced lyrics' scroll is now (it smoothly
    // catches up with the target)
    static OFF: std::cell::Cell<f32> = const { std::cell::Cell::new(0.0) };
}

// блок текста: ищем — индикатор загрузки; нашли — строки; нет — честно / the lyrics block: while looking, the loading indicator;
// found, the lines; none, said honestly
pub fn view(th: &Theme, w: f32, h: f32, elapsed: f32, duration: f32) -> Rectangle {
    let l = Lyrics::read();
    let state = l.state;
    let source = l.source.clone();
    let lines = l.lines.clone();
    drop(l);
    match state {
        State::Idle | State::Loading => Rectangle::new().width(w).height(h).align_child(Center, Center).child(Column::new(children![
            crate::loading::indicator(th, 48.0, true),
            crate::ui::gap(1.0, 12.0),
            label(t("ищу текст…").to_string(), 13.0, th.text_dim.c()),
        ]).align(Center)),
        State::Missing => Rectangle::new().width(w).height(h).align_child(Center, Center).child(Column::new(children![
            label(t("текст не нашёлся").to_string(), 14.0, th.text_dim.c()),
            crate::ui::gap(1.0, 6.0),
            label(t("положи рядом .lrc с тем же именем — подхватится сам").to_string(), 11.5, th.text_dim.a(0.7)),
            crate::ui::gap(1.0, 10.0),
            Rectangle::new().width(140.0).height(30.0).radius(15.0).fill(th.frame_hi.c()).cursor(Pointer).align_child(Center, Center)
                .on_click(|_| { retry(); crate::theme::touch(); })
                .child(label(t("искать снова").to_string(), 12.5, th.text.c())),
        ]).align(Center)),
        State::Found => found(th, w, h, &lines, &source, elapsed, duration),
    }
}

fn found(th: &Theme, w: f32, h: f32, lines: &[(Option<f32>, String)], source: &str, elapsed: f32, duration: f32) -> Rectangle {
    let synced = lines.first().is_some_and(|(t, _)| t.is_some());
    let fs = 17.0;
    let foot = 22.0;
    let area_h = h - foot;
    let src = Rectangle::new().width(w).height(foot).align_child(Center, Center)
        .child(label(format!("{} {source}", t("текст:")), 11.0, th.text_dim.a(0.7)));
    if !synced {
        let text = lines.iter().map(|(_, s)| s.as_str()).collect::<Vec<_>>().join("\n");
        let body = crate::ui::para_c(text, fs, th.text.c(), w - 16.0, 0);
        return Rectangle::new().width(w).height(h).child(Column::new(children![
            ScrollArea::new("lyrics-plain", Column::new(children![body]).width(Parent)).width(Parent).height(area_h),
            src,
        ]));
    }
    let cur = lines.iter().rposition(|(t, _)| t.is_some_and(|t| t <= elapsed + 0.2));
    // высоты строк (текущая — крупнее и жирнее) / the lines' heights (the current one bigger and bolder)
    let gap = 10.0;
    let hs: Vec<f32> = lines.iter().enumerate().map(|(i, (_, s))| {
        let f = if Some(i) == cur { fs * 1.25 } else { fs };
        crate::ui::para_h(if s.is_empty() { "♪" } else { s }, f, w - 16.0, 3)
    }).collect();
    let mut tops = Vec::with_capacity(hs.len());
    let mut y = 0.0;
    for hh in &hs {
        tops.push(y);
        y += hh + gap;
    }
    // текущая строка — на трети высоты, прокрутка догоняет плавно / the current line at a third of the height, the scroll catches
    // up smoothly
    let target = cur.map(|i| tops[i] + hs[i] / 2.0 - area_h * 0.38).unwrap_or(-area_h * 0.3);
    let off = OFF.with(|o| {
        let now = o.get();
        let next = if (target - now).abs() < 0.5 || crate::motion::reduced() { target } else { now + (target - now) * 0.18 };
        o.set(next);
        next
    });
    if (target - off).abs() > 0.5 {
        amane::request_frame();
    }
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    for (i, (ts, s)) in lines.iter().enumerate() {
        let top = tops[i] - off;
        if top + hs[i] < -40.0 || top > area_h + 40.0 {
            continue;
        }
        let dist = cur.map(|c| (i as i64 - c as i64).unsigned_abs() as f32).unwrap_or(3.0);
        let is_cur = Some(i) == cur;
        let col = if is_cur { th.text.c() } else { th.text_dim.a((1.0 - dist * 0.15).clamp(0.35, 0.9)) };
        let f = if is_cur { fs * 1.25 } else { fs };
        let text = if s.is_empty() { "♪".to_string() } else { s.clone() };
        let p = if is_cur { crate::ui::para_cb(text, f, col, w - 16.0, 3) } else { crate::ui::para_c(text, f, col, w - 16.0, 3) };
        let at = ts.unwrap_or(0.0);
        layers.push(Box::new(Rectangle::new().width(w).height(hs[i]).translate(0.0, top).padding(Padding { top: 0.0, right: 8.0, bottom: 0.0, left: 8.0 })
            .cursor(Pointer).on_click(move |_| if duration > 0.0 { crate::mpd::seek_frac(at / duration) })
            .child(p)));
    }
    Rectangle::new().width(w).height(h).child(Column::new(children![
        Rectangle::new().width(w).height(area_h).clip().child(amane::Stack::new(layers)),
        src,
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_parses_and_sorts() {
        let l = parse("[ar:x]\n[00:12.50]два\n[00:01.00][00:20.00]раз\n\n");
        assert_eq!(l.len(), 3);
        assert_eq!(l[0], (Some(1.0), "раз".to_string()));
        assert_eq!(l[1], (Some(12.5), "два".to_string()));
        assert_eq!(l[2].0, Some(20.0));
    }

    #[test]
    fn plain_text_stays_plain() {
        let l = parse("строка один\nстрока два");
        assert_eq!(l, vec![(None, "строка один".to_string()), (None, "строка два".to_string())]);
    }

    // сверка: без регистра, без скобок и хвоста «- Remastered» / matching: no case, no brackets, no "- Remastered" tail
    #[test]
    fn bare_strips_brackets_and_tails() {
        assert_eq!(bare("Song Name (Remastered 2011) [Live]"), "song name");
        assert_eq!(bare("Song - Remastered"), "song");
        assert_eq!(norm("  MiXeD   Case "), "mixed case");
    }

    // страница Genius: несколько блоков, вложенные div, служебная вставка, заголовки частей и сущности
    // a Genius page: several blocks, nested divs, a service insert, part headers and entities
    #[test]
    fn genius_page_to_text() {
        let html = r#"<html><div class="x"><div data-lyrics-container="true" class="Lyrics"><div data-exclude-from-selection="true"><span>3 Contributors</span><div>Song Lyrics</div></div>[Verse 1]<br/>First <a href="/x"><span>line &amp; more</span></a><br/>Don&#x27;t stop<br/><br/><div>[Chorus]</div></div></div><p>junk</p><div data-lyrics-container="true">Chorus line<br>Last line</div></html>"#;
        assert_eq!(genius_text(html), "First line & more\nDon't stop\n\nChorus line\nLast line");
    }
}
