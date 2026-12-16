use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use fontconfig::{CharSet, Fontconfig, Pattern, UnicodeCoverage};
use swash::FontRef;
use swash::scale::ScaleContext;

use crate::Weight;

// asked in this order for letters the text's own font lacks, like japanese
const FALLBACK_FAMILIES: [&str; 2] = ["Noto Sans", "Noto Sans CJK JP"];

/*
 * prismshell (patch 26): families asked before the ones above, set by the app; a pixel interface font with Unifont here keeps
 * the letters it lacks pixelated too, instead of a smooth Noto letter standing out in the middle of a word
 */
static PREFERRED: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn set_fallbacks(families: &[&str]) {
    let new: Vec<String> = families.iter().map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).collect();
    let mut cur = PREFERRED.lock().unwrap_or_else(PoisonError::into_inner);
    if *cur == new {
        return;
    }
    *cur = new;
    drop(cur);
    // letters already looked up go through the new list next time / уже найденные буквы ищутся заново
    FALLBACKS.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

static DEFAULT_FAMILY: LazyLock<Mutex<String>> =
    LazyLock::new(|| Mutex::new(String::from("sans-serif")));

static LOADED: LazyLock<Mutex<HashMap<String, FontRef<'static>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// a variable font's slider positions, kept by the font's key; a font without any isn't listed
static COORDS: LazyLock<Mutex<HashMap<u64, &'static [i16]>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

// a letter and the weight of the text it is in
type FallbackKey = (char, u16);

// the font found for each letter at each weight, none when no installed font has it
static FALLBACKS: LazyLock<Mutex<HashMap<FallbackKey, Option<FontRef<'static>>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

thread_local! {
    // swash keeps its working memory here, so each letter doesn't allocate it again
    static CONTEXT: RefCell<ScaleContext> = RefCell::new(ScaleContext::new());
}

pub fn set_default(family: &str) {
    let mut default_family = DEFAULT_FAMILY
        .lock()
        .unwrap_or_else(PoisonError::into_inner);

    *default_family = String::from(family);
}

// prismshell (patch 39): the weight and, if asked, the italic face
pub fn load_styled(family: Option<&str>, weight: Weight, italic: bool) -> FontRef<'static> {
    let family = match family {
        Some(family) => String::from(family),
        None => DEFAULT_FAMILY
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone(),
    };

    // bold and regular are different files, so each weight is kept apart
    let key = format!("{family} {}{}", weight.style(), if italic { " Italic" } else { "" });

    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(font) = loaded.get(&key) {
        return *font;
    }

    let font = read(&family, weight, italic);

    loaded.insert(key, font);

    font
}

fn read(family: &str, weight: Weight, italic: bool) -> FontRef<'static> {
    let fontconfig = Fontconfig::new().expect("failed to start fontconfig");

    // regular asks for no style, so plain text finds the same file it always did
    let style = match (weight, italic) {
        (Weight::Regular, false) => None,
        (Weight::Regular, true) => Some(String::from("Italic")),
        (other, false) => Some(String::from(other.style())),
        (other, true) => Some(format!("{} Italic", other.style())),
    };

    // prismshell (patch 39): a style the family lacks falls back to its plain face, then to any font, instead of a panic
    let found = fontconfig.find(family, style.as_deref())
        .or_else(|_| fontconfig.find(family, None))
        .or_else(|_| fontconfig.find("sans-serif", None))
        .expect("failed to find any font");

    // a .ttc file holds several fonts, the index says which one
    let index = found.index.unwrap_or(0) as u32;

    open(&found.path.to_string_lossy(), index)
}

fn open(path: &str, index: u32) -> FontRef<'static> {
    let bytes = std::fs::read(path).expect("failed to read font file");

    /*
     * fonts stay loaded until the program exits,
     * so leaking gives bytes that are valid forever
     */
    let bytes = Vec::leak(bytes);

    // fontconfig keeps a variable font's named style in the upper half, the file only knows the lower
    let font_index = index & 0xffff;

    let font = FontRef::from_index(bytes, font_index as usize).expect("failed to parse font");

    // the upper half counts named styles from 1, 0 keeps the font's default
    let instance = index >> 16;

    if instance == 0 {
        return font;
    }

    let Some(style) = font.instances().nth(instance as usize - 1) else {
        return font;
    };

    let coords: Vec<i16> = style.normalized_coords().collect();

    let mut all_coords = COORDS.lock().unwrap_or_else(PoisonError::into_inner);

    all_coords.insert(font.key.value(), Vec::leak(coords));

    font
}

/*
 * where a variable font's sliders sit, like its weight;
 * empty means the font's default, which is all a plain font has
 */
pub fn coords(font: FontRef<'static>) -> &'static [i16] {
    let all_coords = COORDS.lock().unwrap_or_else(PoisonError::into_inner);

    all_coords.get(&font.key.value()).copied().unwrap_or(&[])
}

// the font that has this letter: the text's own font first, then a fallback
pub fn with_letter(font: FontRef<'static>, letter: char) -> (FontRef<'static>, u16) {
    // glyph 0 is the font's placeholder box, which means it lacks the letter
    let id = font.charmap().map(letter);

    if id != 0 {
        return (font, id);
    }

    // so a letter in bold text gets a bold fallback
    let weight = font.attributes().weight().0;

    // a letter no font has draws as the text's own placeholder box
    let Some(fallback) = fallback(letter, weight) else {
        return (font, 0);
    };

    let id = fallback.charmap().map(letter);

    (fallback, id)
}

// swash's working memory for turning letters into outlines and pixels
pub fn with_context<T>(work: impl FnOnce(&mut ScaleContext) -> T) -> T {
    CONTEXT.with_borrow_mut(work)
}

// one letter at a text size: the font that has it, its glyph, and how it measures in pixels
pub struct MeasuredLetter {
    pub font: FontRef<'static>,
    pub id: u16,

    // font units to pixels; a fallback font can measure in other units than the text's own
    pub units: f32,

    // how far the letter moves the pen
    pub advance: f32,
}

pub fn measure_letter(font: FontRef<'static>, letter: char, size: f32) -> MeasuredLetter {
    let (font, id) = with_letter(font, letter);

    let units_per_em = font.metrics(coords(font)).units_per_em;

    let units = size / f32::from(units_per_em);

    let advance = font.glyph_metrics(coords(font)).advance_width(id);

    MeasuredLetter {
        font,
        id,
        units,
        advance: advance * units,
    }
}

fn fallback(letter: char, weight: u16) -> Option<FontRef<'static>> {
    let key = (letter, weight);

    let mut fallbacks = FALLBACKS.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(found) = fallbacks.get(&key) {
        return *found;
    }

    let found = find_covering(letter, weight);

    fallbacks.insert(key, found);

    found
}

/*
 * fontconfig ranks having the letter above the family name, so any font
 * with it ties with noto; the first noto font that has it wins, any other
 * font with it is kept in case no noto font has the letter
 */
fn find_covering(letter: char, weight: u16) -> Option<FontRef<'static>> {
    let fontconfig = Fontconfig::new()?;

    let mut pattern = Pattern::new(&fontconfig).ok()?;

    let preferred = PREFERRED.lock().unwrap_or_else(PoisonError::into_inner).clone();

    for family in &preferred {
        let family = std::ffi::CString::new(family.as_str()).ok()?;

        pattern.add_string(c"family", &family).ok()?;
    }

    for family in FALLBACK_FAMILIES {
        let family = std::ffi::CString::new(family).ok()?;

        pattern.add_string(c"family", &family).ok()?;
    }

    pattern
        .add_integer(c"weight", fontconfig_weight(weight))
        .ok()?;

    let mut charset = CharSet::new(&fontconfig).ok()?;

    charset.add_char(letter).ok()?;

    pattern.add_charset(charset).ok()?;

    let candidates = pattern.sort_fonts(UnicodeCoverage::Trim).ok()?;

    let mut other = None;

    for candidate in candidates.iter() {
        let Ok(family) = candidate.get_string(c"family") else {
            continue;
        };

        let Ok(path) = candidate.filename() else {
            continue;
        };

        let index = candidate.face_index().unwrap_or(0) as u32;

        // prismshell (patch 26): a family the app asked for counts like noto, and wins over it
        let noto = family.starts_with("Noto") || preferred.iter().any(|p| p == family);

        // opening a font file is slow, so a second non-noto font isn't tried
        if !noto && other.is_some() {
            continue;
        }

        let font = load_file(path, index);

        // the fonts with the letter come first, so the first without it ends the search
        if font.charmap().map(letter) == 0 {
            break;
        }

        if noto {
            return Some(font);
        }

        other = Some(font);
    }

    other
}

/*
 * fonts count weight from 100 to 900, fontconfig has its own scale
 * where regular is 80 and bold is 200
 */
fn fontconfig_weight(weight: u16) -> i32 {
    let hundreds = (weight + 50) / 100;

    match hundreds {
        0 | 1 => 0,
        2 => 40,
        3 => 50,
        4 => 80,
        5 => 100,
        6 => 180,
        7 => 200,
        8 => 205,
        _ => 210,
    }
}

fn load_file(path: &str, index: u32) -> FontRef<'static> {
    let key = format!("{path} {index}");

    let mut loaded = LOADED.lock().unwrap_or_else(PoisonError::into_inner);

    if let Some(font) = loaded.get(&key) {
        return *font;
    }

    let font = open(path, index);

    loaded.insert(key, font);

    font
}

// ─── prismshell (patch 29): цветные эмодзи / colour emoji ───
// Буквы рисуются контурами, а у эмодзи-шрифтов контуров нет — там картинки (CBDT у Noto Color Emoji, sbix у Apple) или
// цветные слои (COLR у Twemoji), и эмодзи выходили пустым местом. Флаги, оттенки кожи, семьи через ZWJ и «❤️» — это
// несколько знаков, которые шрифт склеивает в одну картинку правилами GSUB, а буквы здесь идут по одной, без сборки.
// Теперь текст делится на кусочки: обычные буквы — как раньше, а эмодзи-последовательность собирается шрифтом эмодзи
// (swash) целиком и рисуется цветной картинкой (gpu/emoji.rs).
// Letters are drawn as outlines, and emoji fonts have none: they hold pictures (CBDT in Noto Color Emoji, sbix in Apple's)
// or colour layers (COLR in Twemoji), so emoji came out as empty space. Flags, skin tones, ZWJ families and "❤️" are several
// characters the font glues into one picture with GSUB rules, while letters here go one by one with no shaping. Now text is
// split into pieces: plain letters as before, and an emoji sequence is shaped whole by the emoji font (swash) and drawn as a
// colour picture (gpu/emoji.rs).

thread_local! {
    static SHAPER: RefCell<swash::shape::ShapeContext> = RefCell::new(swash::shape::ShapeContext::new());
}

// шрифт рисует в цвете: в нём картинки или цветные слои / the font draws in colour: it holds pictures or colour layers
pub fn is_color(font: FontRef<'static>) -> bool {
    static SEEN: LazyLock<Mutex<HashMap<u64, bool>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);

    *seen.entry(font.key.value()).or_insert_with(|| {
        [b"CBDT", b"sbix", b"COLR"].iter().any(|tag| font.table(swash::tag_from_bytes(tag)).is_some())
    })
}

// шрифт эмодзи: что fontconfig отдаёт за «emoji», если он цветной / the emoji font: what fontconfig gives for "emoji", if it's
// in colour
fn emoji_font() -> Option<FontRef<'static>> {
    static EMOJI: LazyLock<Option<FontRef<'static>>> = LazyLock::new(find_emoji);

    *EMOJI
}

fn find_emoji() -> Option<FontRef<'static>> {
    let fontconfig = Fontconfig::new()?;

    let mut pattern = Pattern::new(&fontconfig).ok()?;

    pattern.add_string(c"family", c"emoji").ok()?;

    let mut charset = CharSet::new(&fontconfig).ok()?;

    charset.add_char('\u{1F600}').ok()?;

    pattern.add_charset(charset).ok()?;

    let candidates = pattern.sort_fonts(UnicodeCoverage::Trim).ok()?;

    for candidate in candidates.iter().take(6) {
        let Ok(path) = candidate.filename() else {
            continue;
        };

        let index = candidate.face_index().unwrap_or(0) as u32;

        let font = load_file(path, index);

        if font.charmap().map('\u{1F600}') == 0 {
            break;
        }

        if is_color(font) {
            return Some(font);
        }
    }

    None
}

fn is_regional(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

fn is_modifier(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

fn is_tag(c: char) -> bool {
    ('\u{E0020}'..='\u{E007F}').contains(&c)
}

// эмодзи по умолчанию, без FE0F: большие блоки пиктограмм и знаки из BMP, которые Unicode показывает картинкой
// emoji by default, without FE0F: the big pictograph blocks and the BMP signs Unicode shows as pictures
fn emoji_default(c: char) -> bool {
    matches!(c as u32,
        0x1F300..=0x1F64F | 0x1F680..=0x1F6FF | 0x1F7E0..=0x1F7EB | 0x1F90C..=0x1F9FF | 0x1FA70..=0x1FAFF
        | 0x1F004 | 0x1F0CF | 0x1F18E | 0x1F191..=0x1F19A | 0x1F201 | 0x1F21A | 0x1F22F | 0x1F232..=0x1F236
        | 0x1F238..=0x1F23A | 0x1F250 | 0x1F251
        | 0x231A | 0x231B | 0x23E9..=0x23EC | 0x23F0 | 0x23F3 | 0x25FD | 0x25FE | 0x2614 | 0x2615 | 0x2648..=0x2653
        | 0x267F | 0x2693 | 0x26A1 | 0x26AA | 0x26AB | 0x26BD | 0x26BE | 0x26C4 | 0x26C5 | 0x26CE | 0x26D4 | 0x26EA
        | 0x26F2 | 0x26F3 | 0x26F5 | 0x26FA | 0x26FD | 0x2705 | 0x270A | 0x270B | 0x2728 | 0x274C | 0x274E
        | 0x2753..=0x2755 | 0x2757 | 0x2795..=0x2797 | 0x27B0 | 0x27BF | 0x2B1B | 0x2B1C | 0x2B50 | 0x2B55)
}

// может ли с этого знака начинаться эмодзи — быстрая проверка, чтобы обычный текст шёл старым путём
// could an emoji start here: a quick check so plain text keeps the old path
fn maybe_emoji(c: char) -> bool {
    c == '\u{FE0F}' || c == '\u{20E3}' || is_regional(c) || emoji_default(c)
}

// сколько знаков с начала — одна эмодзи-последовательность; 0 — это не эмодзи
// how many characters from the start make one emoji sequence; 0 means it's not an emoji
fn emoji_len(s: &[char]) -> usize {
    let Some(&first) = s.first() else {
        return 0;
    };

    // флаг — пара региональных букв / a flag is a pair of regional letters
    if is_regional(first) {
        return if s.get(1).copied().is_some_and(is_regional) { 2 } else { 1 };
    }

    // клавиша: цифра, # или *, потом FE0F и 20E3 / a keycap: a digit, # or *, then FE0F and 20E3
    if first.is_ascii_digit() || first == '#' || first == '*' {
        let mut i = 1;

        if s.get(i) == Some(&'\u{FE0F}') {
            i += 1;
        }

        return if s.get(i) == Some(&'\u{20E3}') { i + 1 } else { 0 };
    }

    if !emoji_default(first) && s.get(1) != Some(&'\u{FE0F}') {
        return 0;
    }

    // дальше — FE0F, оттенки кожи, теги (флаги регионов) и склейки через ZWJ / then FE0F, skin tones, tags (region flags)
    // and joins through ZWJ
    let mut i = 1;

    loop {
        match s.get(i) {
            Some(&c) if c == '\u{FE0F}' || is_modifier(c) || is_tag(c) => i += 1,
            Some(&'\u{200D}') if s.get(i + 1).is_some() => i += 2,
            _ => break,
        }
    }

    i
}

// эмодзи-последовательность, собранная шрифтом эмодзи; нет такого шрифта или знака в нём — None, и знаки пойдут по одному
// an emoji sequence shaped by the emoji font; no such font or character in it gives None, and the characters go one by one
fn emoji_run(chars: &[char], size: f32) -> Option<Vec<MeasuredLetter>> {
    let font = emoji_font()?;

    if font.charmap().map(chars[0]) == 0 {
        return None;
    }

    let text: String = chars.iter().collect();

    let units = size / f32::from(font.metrics(&[]).units_per_em);

    let mut out = Vec::new();

    SHAPER.with_borrow_mut(|context| {
        let mut shaper = context.builder(font).build();

        shaper.add_str(&text);

        shaper.shape_with(|cluster| {
            for glyph in cluster.glyphs {
                out.push(MeasuredLetter {
                    font,
                    id: glyph.id,
                    units,
                    advance: glyph.advance * units,
                });
            }
        });
    });

    // склейка без ширины, которую шрифт не съел (одинокий ZWJ), ничего не рисует / a zero-width joiner the font didn't
    // swallow draws nothing
    out.retain(|letter| letter.id != 0 || letter.advance > 0.0);

    (!out.is_empty()).then_some(out)
}

// текст по кусочкам, как он рисуется: буквы — по одной, эмодзи-последовательности — целиком
// text in the pieces it's drawn in: letters one by one, emoji sequences whole
pub fn measure_text(font: FontRef<'static>, text: &str, size: f32) -> Vec<MeasuredLetter> {
    if !text.chars().any(maybe_emoji) {
        return text.chars().map(|letter| measure_letter(font, letter, size)).collect();
    }

    let chars: Vec<char> = text.chars().collect();

    let mut out = Vec::with_capacity(chars.len());

    let mut i = 0;

    while i < chars.len() {
        let n = emoji_len(&chars[i..]);

        if n > 0 {
            if let Some(run) = emoji_run(&chars[i..i + n], size) {
                out.extend(run);

                i += n;

                continue;
            }
        }

        out.push(measure_letter(font, chars[i], size));

        i += 1;
    }

    out
}

#[cfg(test)]
mod emoji_tests {
    use super::emoji_len;

    fn len(s: &str) -> usize {
        emoji_len(&s.chars().collect::<Vec<_>>())
    }

    #[test]
    fn sequences() {
        assert_eq!(len("🇩🇪 Берлин"), 2);
        assert_eq!(len("👨‍👩‍👧 семья"), 5);
        assert_eq!(len("👍🏽!"), 2);
        assert_eq!(len("❤️ love"), 2);
        assert_eq!(len("❤ text"), 0);
        assert_eq!(len("1️⃣"), 3);
        assert_eq!(len("12"), 0);
        assert_eq!(len("😀😀"), 1);
        assert_eq!(len("abc"), 0);
        assert_eq!(len("🏴󠁧󠁢󠁳󠁣󠁴󠁿"), 7);
    }
}
