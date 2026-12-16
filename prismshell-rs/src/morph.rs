// смена облика кругом (неко, 16.12: «использовать эту анимацию для переключения тем и цветовых схем, а то это резко
// меняется, интерфейс перестраивается»). Перед сменой шелл снимает экран (grim), кладёт снимок поверх всего, меняет тему
// под ним один раз, а потом в снимке растёт круглая дыра из левого нижнего угла — как у смены обоев. Каждый кадр рисуется
// одно окно со снимком; всё остальное перестраивается только раз, под снимком (неко: «точечная нагрузка, не страшно»)
// a change of look as a circle (neko, 16 Dec: "use that animation for switching themes and colour schemes, it changes
// abruptly and the interface rebuilds"). Before the change the shell captures the screen (grim), lays the shot over
// everything, changes the theme once under it, and then a round hole grows in the shot from the bottom left corner, like the
// wallpaper change. Every frame only the one window with the shot is drawn; everything else rebuilds once, under the shot
// (neko: "a pinpoint load, not scary")

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use amane::{Full, Image, Keyboard, Layer, LayerWindow, Monitor, Parent, Rectangle, Service, Stack, Widget, Zone};


use crate::theme::Theme;

const GROW_MS: f32 = 700.0;
// сколько дать интерфейсу перестроиться под снимком / how long the interface gets to rebuild under the shot
const SETTLE_MS: u64 = 120;

#[derive(Default)]
struct State {
    // экран → снимок / a screen → its shot
    shots: HashMap<String, String>,
    // снимки на экране, можно менять / the shots are on screen, the change may go ahead
    shown: bool,
    // когда пошёл круг / when the circle started
    grow_at: Option<Instant>,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);
// сколько раз окно снимка рисовалось / how many times the shot window has been drawn
static VIEWS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn dir() -> std::path::PathBuf {
    std::path::PathBuf::from(std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".into())).join("prismshell-morph")
}

// отпечаток облика: цвета темы / the look's fingerprint: the theme's colours
fn look() -> String {
    let th = <Theme as Service>::read();
    format!("{:?}{:?}{:?}{:?}{:?}", th.frame, th.surface, th.accent, th.text, th.card)
}

pub fn busy() -> bool {
    STATE.lock().map(|s| s.is_some()).unwrap_or(false)
}

// сменить облик кругом: apply выполнится, когда снимок уже лежит поверх / change the look as a circle: apply runs once the
// shot lies on top
pub fn run(apply: impl FnOnce() + Send + 'static) {
    // уже идёт или анимации выключены — сразу / already running, or animations are off: at once
    if crate::motion::reduced() || busy() {
        apply();
        return;
    }
    if let Ok(mut s) = STATE.lock() {
        *s = Some(State::default());
    }
    crate::sys::bg(move || {
        let _ = std::fs::create_dir_all(dir());
        let stamp = Instant::now().elapsed().as_nanos() ^ std::process::id() as u128;
        let outs = crate::idle::outputs();
        let mut shots = HashMap::new();
        for (i, name) in outs.iter().enumerate() {
            // JPEG — быстро; grim без него — PNG без сжатия / JPEG is quick; a grim without it: an uncompressed PNG
            let p = dir().join(format!("{stamp:x}-{i}.jpg")).to_string_lossy().into_owned();
            let q = dir().join(format!("{stamp:x}-{i}.png")).to_string_lossy().into_owned();
            if crate::sys::run(&["grim", "-o", name, "-t", "jpeg", "-q", "92", &p]).ok {
                shots.insert(name.clone(), p);
            } else if crate::sys::run(&["grim", "-o", name, "-t", "png", "-l", "0", &q]).ok {
                shots.insert(name.clone(), q);
            }
        }
        if shots.is_empty() {
            // снять не вышло — без анимации / couldn't capture: no animation
            if let Ok(mut s) = STATE.lock() {
                *s = None;
            }
            apply();
            return;
        }
        if let Ok(mut s) = STATE.lock()
            && let Some(st) = s.as_mut()
        {
            st.shots = shots;
        }
        amane::request_frame();
        crate::theme::touch();
        // ждём, пока снимок ляжет на экран (не дольше секунды) / wait until the shot is on screen (a second at most)
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(1) && !STATE.lock().map(|s| s.as_ref().is_some_and(|x| x.shown)).unwrap_or(true) {
            std::thread::sleep(Duration::from_millis(16));
        }
        // тема подхватывает изменение не сразу: круг ждёт, пока она правда сменится, иначе в дыре видно старое (не дольше 2 с)
        // the theme picks the change up a moment later: the circle waits until it really has changed, or the hole shows the old
        // look (2 s at most)
        let before = look();
        apply();
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_secs(2) && look() == before {
            crate::theme::touch();
            std::thread::sleep(Duration::from_millis(20));
        }
        // цвета сменились сразу, а окна перерисуются в ближайших кадрах: ждём три кадра этого окна (кадр рисует все окна шелла
        // по очереди), не дольше 3 с / the colours change at once, the windows redraw in the next frames: wait for three frames of
        // this window (a frame draws every shell window in turn), 3 s at most
        let n0 = VIEWS.load(std::sync::atomic::Ordering::Relaxed);
        let t2 = Instant::now();
        while t2.elapsed() < Duration::from_secs(3) && VIEWS.load(std::sync::atomic::Ordering::Relaxed) < n0 + 3 {
            amane::request_frame();
            crate::theme::touch();
            std::thread::sleep(Duration::from_millis(10));
        }
        std::thread::sleep(Duration::from_millis(SETTLE_MS));
        if let Ok(mut s) = STATE.lock()
            && let Some(st) = s.as_mut()
        {
            st.grow_at = Some(Instant::now());
        }
        amane::request_frame();
        crate::theme::touch();
    });
}

pub fn view(monitor: &Monitor) -> LayerWindow {
    let ns = "prismshell-morph";
    // тема читается сразу: theme::touch из фона будит это окно, когда снимок готов (без чтения службы Аманэ его не будит)
    // the theme is read right away: theme::touch from the background wakes this window once the shot is ready (Amane doesn't
    // wake a window that reads no service)
    let th = Theme::read();
    VIEWS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (shot, grow) = {
        let s = STATE.lock().ok();
        let st = s.as_ref().and_then(|s| s.as_ref());
        (st.and_then(|x| x.shots.get(&monitor.name).cloned()), st.and_then(|x| x.grow_at))
    };
    let Some(shot) = shot else {
        crate::popup::lowered(ns);
        return crate::popup::idle(ns);
    };
    amane::request_frame();
    let img = Image::cover(shot.clone());
    if !img.ready() {
        // снимок ещё грузится — пока пусто (интерфейс под ним ещё старый) / the shot is still loading: empty for now (the interface
        // under it is still the old one)
        return crate::popup::idle(ns);
    }
    if let Ok(mut s) = STATE.lock()
        && let Some(st) = s.as_mut()
    {
        st.shown = true;
    }
    let (sw, sh) = (monitor.width as f32, monitor.height as f32);
    let mut layers: Vec<Box<dyn Widget>> = vec![Box::new(Rectangle::new().width(sw).height(sh).fill(Image::cover(shot)))];
    if let Some(at) = grow {
        let k = at.elapsed().as_secs_f32() * 1000.0 * crate::motion::speed() / GROW_MS;
        if k >= 1.0 {
            finish();
            return crate::popup::idle(ns);
        }
        let e = 1.0 - (1.0 - k).powi(3);
        let (cx, cy, far) = crate::wallpaper::corner(&th, sw, sh);
        let r = (far * e).max(0.5);
        layers.push(Box::new(Rectangle::new().width(2.0 * r).height(2.0 * r).translate(cx - r, cy - r)
            .radius(amane::Round).fill(amane::Mask)));
    }
    // свежая поверхность — поверх всех окошек слоя / a fresh surface, above every popup of the layer
    crate::popup::raise(ns, LayerWindow::new()
        .width(Full)
        .height(Full)
        .layer(Layer::Overlay)
        .space(Zone::Ignore)
        .keyboard(Keyboard::None)
        .click_through()
        .namespace(ns)
        .child(Rectangle::new().width(Parent).height(Parent).align_child(amane::Start, amane::Start).child(Stack::new(layers))))
}

fn finish() {
    let files: Vec<String> = STATE.lock().ok().and_then(|mut s| s.take()).map(|s| s.shots.into_values().collect()).unwrap_or_default();
    for f in files {
        let _ = std::fs::remove_file(f);
    }
}

