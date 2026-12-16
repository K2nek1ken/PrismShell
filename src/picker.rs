// выбор обоев (Ctrl+Shift+F, меню панели, настройки) — карусель, как WallpaperPicker.qml старого шелла: в центре картинка
// целиком, к краям — всё сильнее «сложены» в полоски. Колесо, ← → (и A/D) — листать, ЛКМ / Enter — поставить, Delete — в
// корзину, «выбрать файл…» — свой файл (копируется в ~/.local/share/prismshell/wallpapers, чтобы обои не пропали вместе с
// исходником). Живые обои (гифки, видео) показываются кадром-постером со значком
// the wallpaper picker (Ctrl+Shift+F, the bar menu, the settings): a carousel like the old shell's WallpaperPicker.qml: the picture
// in the centre is whole, towards the edges they're more and more "folded" into strips. The wheel, ← → (and A/D) flip, left
// click / Enter sets it, Delete moves it to the trash, "choose a file…" picks your own (copied into ~/.local/share/prismshell/wallpapers so
// the wallpaper doesn't vanish with the original). Live wallpapers (GIFs, video) show a poster frame with a badge

use std::cell::RefCell;

use amane::{
    Animation, Center, Color, Full, Key, Keyboard, Layer, LayerWindow, Padding, Parent, Pointer, Rectangle, Row, Service,
    Stack, Widget, Zone, children,
};

use crate::l10n::t;
use crate::state::Hover;
use crate::theme::Theme;
use crate::ui::{icon, label};

const MIN_W: f32 = 46.0;
const GAP: f32 = 10.0;
const FOLD: f32 = 1.15;
const SHOWN: f32 = 3.0;

struct Picker {
    open: bool,
    choosing: bool,
    files: Vec<String>,
    index: usize,
    pos: Animation,
    fade: Animation,
}

thread_local! {
    static P: RefCell<Picker> = RefCell::new(Picker {
        open: false, choosing: false, files: Vec::new(), index: 0,
        pos: crate::motion::spatial(0.0), fade: crate::motion::effects(0.0),
    });
}

// ставим через сервис, чтобы окно перерисовалось / changed via a service so the window redraws
fn poke() {
    Hover::set("picker-poke", true);
    Hover::set("picker-poke", false);
}

fn dir() -> std::path::PathBuf {
    let home = std::env::var("HOME").unwrap_or_default();
    std::path::PathBuf::from(format!("{home}/.local/share/prismshell/wallpapers"))
}

// файлы обоев, новые — первыми / wallpaper files, newest first
fn scan() -> Vec<String> {
    let _ = std::fs::create_dir_all(dir());
    let exts = ["jpg", "jpeg", "png", "webp", "gif", "mp4", "webm", "mkv", "mov", "m4v"];
    let mut v: Vec<(std::time::SystemTime, String)> = std::fs::read_dir(dir()).into_iter().flatten().flatten().filter_map(|e| {
        let p = e.path();
        let ext = p.extension()?.to_str()?.to_lowercase();
        if !exts.contains(&ext.as_str()) {
            return None;
        }
        Some((e.metadata().and_then(|m| m.modified()).ok()?, p.to_string_lossy().into_owned()))
    }).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    v.into_iter().map(|x| x.1).collect()
}

pub fn toggle() {
    let open = P.with(|p| !p.borrow().open);
    if !open {
        close();
        return;
    }
    crate::state::Ui::write().close_all();
    let files = scan();
    let cur = crate::palette::wallpaper();
    let i = files.iter().position(|f| *f == cur).unwrap_or(0);
    // постеры для видео и гифок — в фоне / posters for video and GIFs in the background
    let need: Vec<String> = files.iter().filter(|f| crate::wallpaper::still(f).is_empty()).cloned().collect();
    if !need.is_empty() {
        crate::sys::bg(move || {
            for f in need {
                crate::palette::still(&f);
                poke();
            }
        });
    }
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.open = true;
        p.files = files;
        p.index = i;
        p.pos = crate::motion::spatial(i as f32);
        p.fade.to(1.0);
    });
    poke();
}

pub fn close() {
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.open = false;
        p.fade.to(0.0);
    });
    poke();
}

fn go(i: i64) {
    P.with(|p| {
        let mut p = p.borrow_mut();
        let n = p.files.len() as i64;
        if n == 0 {
            return;
        }
        let i = i.clamp(0, n - 1) as usize;
        p.index = i;
        p.pos.to(i as f32);
    });
    poke();
}

fn pick(i: usize) {
    go(i as i64);
    let f = P.with(|p| p.borrow().files.get(i).cloned());
    if let Some(f) = f {
        crate::palette::set_wallpaper(&f);
        crate::theme::touch();
    }
}

fn trash_current() {
    let (f, i) = P.with(|p| { let p = p.borrow(); (p.files.get(p.index).cloned(), p.index) });
    let Some(f) = f else { return };
    crate::sys::sh(r#"gio trash "$1" 2>/dev/null || rm -f "$1""#, &[&f]);
    P.with(|p| {
        let mut p = p.borrow_mut();
        p.files = scan();
        let n = p.files.len();
        p.index = i.min(n.saturating_sub(1));
        let idx = p.index as f32;
        p.pos.to(idx);
    });
    poke();
}

// свой файл: zenity / kdialog → копия в нашу папку → поставить / your own file: zenity / kdialog → a copy in our folder → set it
fn choose() {
    P.with(|p| p.borrow_mut().choosing = true);
    poke();
    let title = t("Обои").to_string();
    let d = dir().to_string_lossy().into_owned();
    std::thread::spawn(move || {
        let o = crate::sys::sh(r#"f=$(if command -v zenity >/dev/null; then zenity --file-selection --title="$1" --file-filter="*.png *.jpg *.jpeg *.webp *.gif *.mp4 *.webm *.mkv *.mov";
            else kdialog --title "$1" --getopenfilename "$HOME" "image/png image/jpeg image/webp image/gif video/mp4 video/webm video/x-matroska video/quicktime"; fi) && [ -n "$f" ] || exit 1;
            mkdir -p "$2"; d="$2/$(date +%s)-$(basename "$f")"; cp -- "$f" "$d" && echo "$d""#, &[&title, &d]);
        let path = o.out.trim().to_string();
        if !path.is_empty() {
            crate::palette::set_wallpaper(&path);
            crate::palette::still(&path);
        }
        // вернуться в карусель с новым файлом в начале / back to the carousel with the new file first
        crate::sys::bg(|| {});
        PENDING.lock().map(|mut p| *p = Some(path)).ok();
        poke();
    });
}

static PENDING: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn width_at(center_w: f32, t: f32) -> f32 {
    MIN_W + (center_w - MIN_W) * (-FOLD * t.abs()).exp()
}

fn offset_at(center_w: f32, t: f32) -> f32 {
    let a = t.abs();
    let integral = MIN_W * a + (center_w - MIN_W) * (1.0 - (-FOLD * a).exp()) / FOLD;
    t.signum() * (integral + GAP * a)
}

fn on_key(k: Key) {
    let i = P.with(|p| p.borrow().index) as i64;
    match k {
        Key::Escape => if !crate::menu::esc_first() { close() },
        Key::Left => go(i - 1),
        Key::Right => go(i + 1),
        Key::Enter | Key::Space => pick(i as usize),
        Key::Delete => trash_current(),
        Key::Character(c) => match c.to_lowercase().next().unwrap_or(' ') {
            'a' | 'ф' => go(i - 1),
            'd' | 'в' => go(i + 1),
            _ => {}
        },
        _ => {}
    }
}

pub fn view() -> LayerWindow {
    let ns = "prismshell-picker";
    // вернулись из выбора файла / back from the file chooser
    if let Some(Some(path)) = PENDING.lock().ok().map(|mut p| p.take()) {
        P.with(|p| {
            let mut p = p.borrow_mut();
            p.choosing = false;
            p.files = scan();
            let i = p.files.iter().position(|f| *f == path).unwrap_or(0);
            p.index = i;
            p.pos = crate::motion::spatial(i as f32);
        });
    }
    let (open, choosing, files, index, pos, fade) = P.with(|p| {
        let p = p.borrow();
        (p.open, p.choosing, p.files.clone(), p.index, p.pos.value(), p.fade.value())
    });
    // окно выбора файла поверх слоёв шелла (правило mango) — карусель остаётся на месте; без патча прячется, иначе его не видно
    // the file chooser above the shell's layers (a mango rule): the carousel stays put; without the patch it hides, or the
    // chooser can't be seen
    if (!open && fade < 0.01) || (choosing && !crate::mangocfg::chooser_over_shell()) {
        crate::popup::lowered(ns);
        return crate::popup::idle(ns);
    }
    let th = Theme::read();
    let hov = Hover::read();
    let (sw, sh) = crate::ui::screen();
    let center_w = (sw * 0.46).min(760.0);
    let center_h = center_w * 9.0 / 16.0;
    let cur = crate::palette::wallpaper();

    // слоты — от дальних к ближнему, чтобы центр лёг сверху / slots from the far ones to the near one so the centre lies on top
    let mut idx: Vec<usize> = (0..files.len()).filter(|i| (*i as f32 - pos).abs() < SHOWN + 1.5).collect();
    idx.sort_by(|a, b| (*b as f32 - pos).abs().partial_cmp(&(*a as f32 - pos).abs()).unwrap_or(std::cmp::Ordering::Equal));
    let mut layers: Vec<Box<dyn Widget>> = Vec::new();
    for i in idx {
        let t = i as f32 - pos;
        let w = width_at(center_w, t);
        let h = center_h * (1.0 - 0.18 * t.abs().min(1.0));
        let x = sw / 2.0 + offset_at(center_w, t) - w / 2.0;
        let y = (sh - h) / 2.0;
        let op = (SHOWN + 1.0 - t.abs()).clamp(0.0, 1.0);
        let f = &files[i];
        let still = crate::wallpaper::still(f);
        let ext = std::path::Path::new(f).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let live = ["mp4", "webm", "mkv", "mov", "m4v", "gif", "webp"].contains(&ext.as_str());
        let video = ["mp4", "webm", "mkv", "mov", "m4v"].contains(&ext.as_str());
        if live && still.is_empty() {
            crate::videowall::ensure_poster(f);
        }
        // живые обои — движутся прямо тут: гифка своими кадрами, видео — кадрами-превью (до 5 с, 30 к/с, videowall.rs); пока не
        // готово — постер / live wallpapers move right here: a GIF by its own frames, a video by its preview frames (up to 5 s,
        // 30 fps, videowall.rs); until ready, the poster
        // лёгкое превью — движется только выбранная плитка, полное — все на виду (videowall.rs). Кадр показывается, когда
        // загружен, до того — прежний этой же плитки; следующий грузится заранее — без пустых миганий
        // light preview: only the chosen tile moves, full: every tile in view (videowall.rs). A frame shows once loaded, this
        // tile's previous one until then; the next loads ahead: no empty flashes
        thread_local! {
            static LAST_GOOD: std::cell::RefCell<std::collections::HashMap<String, String>> = std::cell::RefCell::new(std::collections::HashMap::new());
        }
        let mut raw_frame = false;
        let moving = if t.abs() > 0.5 && !(video && crate::videowall::full_preview()) {
            None
        } else if video {
            crate::videowall::preview(f).and_then(|d| {
                if let Some(n) = crate::gifanim::sequence_next(&d) {
                    let _ = amane::Image::loaded(&n);
                }
                let cur = crate::gifanim::sequence(&d)?;
                raw_frame = true;
                if amane::Image::loaded(&cur) {
                    LAST_GOOD.with(|l| l.borrow_mut().insert(f.clone(), cur.clone()));
                    Some(cur)
                } else {
                    LAST_GOOD.with(|l| l.borrow().get(f).cloned())
                }
            })
        } else {
            crate::gifanim::frame(f)
        };
        raw_frame &= moving.is_some();
        let shown = moving.unwrap_or(still);
        let pic = Rectangle::new().width(w).height(h).radius(28.0).clip()
            // кадр превью — как есть (маленький, копия под размер только раздула бы память) / a preview frame as it is (small; a
            // copy at tile size would only bloat memory)
            .fill(if shown.is_empty() { th.surface.c().into() } else if raw_frame { amane::Fill::from(amane::Image::cover(shown)) }
                  else { amane::Fill::from(crate::ui::small_cover(shown, w, h)) })
            .border(if *f == cur { 3.0 } else { 0.0 }, th.accent.c());
        let mut inner: Vec<Box<dyn Widget>> = vec![Box::new(pic),
            Box::new(Rectangle::new().width(w).height(h).radius(28.0).fill(Color::rgba(0, 0, 0, ((t.abs() * 0.22).min(0.55) * 255.0) as u8)))];
        if live && w > 90.0 {
            inner.push(Box::new(Rectangle::new().width(w).height(h).padding(12.0).align_child(amane::End, amane::Start)
                .child(Rectangle::new().width(30.0).height(30.0).radius(15.0).fill(Color::rgba(0, 0, 0, 128)).align_child(Center, Center)
                    .child(icon(if video { "videocam" } else { "play_arrow" }, 13.0, Color::rgba(255, 255, 255, 255))))));
        }
        layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).padding(Padding { top: y, right: 0.0, bottom: 0.0, left: x.max(-w) })
            .child(Rectangle::new().width(w).height(h).opacity(op).cursor(Pointer)
                .on_click(move |_| pick(i))
                .child(Stack::new(inner)))));
    }
    let n = files.len();
    let below_y = (sh + center_h) / 2.0 + 26.0;
    let hint = if n > 0 { format!("{} / {n}{}", index + 1, t("   ·   ← → или колесо, ЛКМ / Enter — поставить, Delete — в корзину")) } else { crate::l10n::v("обоев пока нет — выбери файл кнопкой ниже", "обоев пока нет. голые стены — выбери файл кнопкой ниже.").to_string() };
    let btn_w = crate::ui::text_width(t("выбрать файл…"), 13.0) + 44.0 + 23.0;
    let hot = hov.is("picker-choose");
    layers.push(Box::new(Rectangle::new().width(Parent).height(Parent).padding(Padding { top: below_y, right: 0.0, bottom: 0.0, left: 0.0 })
        .align_child(Center, amane::Start)
        .child(amane::Column::new(children![
            Rectangle::new().width(sw).height(20.0).align_child(Center, Center).child(label(hint, 12.0, th.text_dim.c())),
            crate::ui::gap(1.0, 14.0),
            Rectangle::new().width(sw).height(44.0).align_child(Center, Center).child(
                Rectangle::new().width(btn_w).height(44.0).radius(22.0).fill(th.accent.c()).cursor(Pointer)
                    .on_hover(|inside| Hover::set("picker-choose", inside))
                    .on_click(|_| choose())
                    .child(Rectangle::new().width(btn_w).height(44.0).radius(22.0)
                        .fill(if hot { th.on_accent.a(0.12) } else { Color::TRANSPARENT }).align_child(Center, Center)
                        .child(Row::new(children![
                            icon("folder_open", 15.0, th.on_accent.c()),
                            label(t("выбрать файл…"), 13.0, th.on_accent.c()).weight(amane::Weight::Bold),
                        ]).gap(8.0).align(Center)))),
        ]))));
    // карусель выплывает чуть из глубины и уходит туда же (неко, 16.12: «нет анимаций появления и исчезновения»)
    // the carousel floats up a little from the depth and leaves the same way (neko, 16 Dec: "no appear and disappear animations")
    let fk = fade.clamp(0.0, 1.0);
    let stage = Rectangle::new().width(Parent).height(Parent).opacity(fk).scale(0.94 + 0.06 * fk)
        .on_scroll(move |s| { let n = crate::ui::steps("picker", s.y); if n != 0 { go(index as i64 + n as i64) } })
        .child(Stack::new(layers));
    drop(hov);
    crate::popup::raise(ns, LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(if open && !choosing { Keyboard::Exclusive } else { Keyboard::None })
        .namespace(ns)
        .on_key(on_key)
        // нажатие в панели закрывает открытое над ней меню (она выше ловушки) / a press in the panel closes a menu open over it (it sits above the catcher)
        .on_press(|_| crate::menu::dismiss(false))
        .child(Stack::new(vec![
            // фон размыт своим, постоянным размытием (≈6 пикселей экрана), а не тем, что выбран в настройках: выбор выглядит
            // выделенным (неко, 16.12) / the background is blurred by our own fixed blur (≈6 screen pixels), not the one set in
            // the settings: the choice looks singled out (neko, 16 Dec)
            // с нашим mango фон размывает он сам, вживую: видно и окна, и смену обоев кругом; без него — своя размытая копия
            // обоев / with our mango it blurs the background itself, live: the windows and the wallpaper's circle show; without
            // it, our own blurred copy of the wallpaper
            if crate::mangocfg::picker_blur() {
                Box::new(Rectangle::new().width(1.0).height(1.0)) as Box<dyn Widget>
            } else {
                Box::new(Rectangle::new().width(Parent).height(Parent).opacity(fk)
                    .fill(match crate::wallpaper::still(&cur) { p if p.is_empty() => amane::Fill::from(th.frame.c()),
                        p => amane::Fill::from(amane::Image::cover(p).thumbnail(960, 540).blurred(3)) })) as Box<dyn Widget>
            },
            Box::new(Rectangle::new().width(Parent).height(Parent).fill(Color::rgba(0, 0, 0, (0.4 * fk * 255.0) as u8))
                .on_click(|_| close())
                .child(stage)),
        ])))
}
