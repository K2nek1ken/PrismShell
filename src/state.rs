// состояние интерфейса, которое меняется только от действий: что открыто, что выбрано, над чем курсор.
// Окна в Аманэ перерисовываются из «вида» с нуля каждый кадр, поэтому всё, что должно пережить кадр, живёт тут
// interface state that only changes through actions: what's open, what's selected, what the cursor is over.
// In Amane windows are rebuilt from the "view" from scratch every frame, so everything that must outlive a frame lives here

use std::collections::HashSet;
use std::time::Duration;

use amane::{Animation, Easing, Service};

use crate::clipboard::ClipItem;
use crate::menu::Menu;

pub fn fade() -> Animation {
    Animation::new(0.0).duration(Duration::from_millis(220)).easing(Easing::Out)
}

pub struct Ui {
    // меню приложений / the app menu
    pub launcher: bool,
    pub launcher_k: Animation,
    pub launcher_sel: usize,
    pub launcher_top: usize,
    pub launcher_query: String,
    // открытая категория меню приложений / the app menu's open category
    pub launcher_cat: String,
    // трей на панели раскрыт / the bar's tray is expanded
    pub tray_open: bool,

    // буфер обмена / the clipboard
    pub clip: bool,
    pub clip_k: Animation,
    pub clip_sel: usize,
    pub clip_top: usize,
    pub clip_query: String,
    pub clip_items: Vec<ClipItem>,
    // калькулятор / the calculator
    pub calc: bool,
    pub calc_k: Animation,
    pub calc_hist: Vec<(String, String)>,
    pub calc_fresh: bool, // в строке — только что посчитанный ответ / the line holds an answer just computed
    pub calc_tick: u64,

    // открытое контекстное меню (трей, уведомление) / the open context menu (tray, notification)
    pub menu: Option<Menu>,
    pub menu_k: Animation,
    // открытое подменю: номер пункта и его высота в меню / the open submenu: the item number and its height in the menu
    pub menu_sub: Option<(usize, f32)>,

    // быстрая панелька по ПКМ на переключателе борда: что и где (верхний левый угол на экране)
    // the quick panel from a right click on a dashboard toggle: what and where (the top-left corner on screen)
    pub quick: Option<(crate::quick::Quick, f32, f32)>,
    pub quick_k: Animation,

    // окошко, растущее из панели (центр уведомлений, дальше — быстрые настройки): какое, на каком экране, где центр
    // a popup growing out of the bar (the notification centre, later quick settings): which, on which screen, where its centre is
    pub pop: Option<Pop>,
    pub pop_monitor: String,
    pub pop_x: f32,
    pub pop_k: Animation,
    // монитор системы / the system monitor
    pub monitor: bool,
    pub monitor_k: Animation,
    pub monitor_on: String,

    // быстрые настройки: открыт ли ряд кнопок питания; Wi-Fi: открыта ли форма «новая сеть», скрытая ли она
    // quick settings: whether the power buttons row is open; Wi-Fi: whether the "new network" form is open, whether it's hidden
    pub wifi_adding: bool,
    pub wifi_hidden: bool,

    // дашборд: открыт, держится ли хоткеем, вкладка, раскрытие, сдвиг страниц; календарь — на сколько месяцев пролистан
    // the dashboard: open, held by the hotkey, the tab, the reveal, the page slide; the calendar: how many months it's flipped
    pub dash: bool,
    pub dash_pinned: bool,
    pub dash_tab: usize,
    pub dash_k: Animation,
    pub dash_slide: Animation,
    pub cal_shift: i32,
    // открытый раздел настроек / the open settings section
    pub settings_tab: usize,
    // открытая страница музыки / the open music page
    pub music_page: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Pop {
    Qs,
    Wifi,
    Bt,
    Audio,
    Battery,
    Notifs,
    Vpn,
}

impl Service for Ui {
    fn new() -> Self {
        Ui {
            launcher: false,
            launcher_k: fade(),
            launcher_sel: 0,
            launcher_top: 0,
            launcher_query: String::new(),
            launcher_cat: String::from("all"),
            tray_open: false,
            clip: false,
            clip_k: fade(),
            clip_sel: 0,
            clip_top: 0,
            clip_query: String::new(),
            clip_items: Vec::new(),
            calc: false,
            calc_k: fade(),
            calc_hist: Vec::new(),
            calc_fresh: false,
            calc_tick: 0,
            menu: None,
            menu_k: fade(),
            menu_sub: None,
            quick: None,
            quick_k: fade(),
            pop: None,
            pop_monitor: String::new(),
            pop_x: 0.0,
            pop_k: Animation::new(0.0).duration(Duration::from_millis(300)).easing(Easing::Out),
            monitor: false,
            monitor_k: crate::motion::spatial(0.0),
            monitor_on: String::new(),
            wifi_adding: false,
            wifi_hidden: false,
            dash: false,
            dash_pinned: false,
            dash_tab: 0,
            dash_k: Animation::new(0.0).duration(Duration::from_millis(350)).easing(Easing::Out),
            dash_slide: Animation::new(0.0).duration(Duration::from_millis(300)).easing(Easing::Out),
            cal_shift: 0,
            settings_tab: 0,
            music_page: 0,
        }
    }

    // само по себе ничего не меняется / nothing changes on its own
    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

impl Ui {
    // открыто одно всплывающее окно за раз: открыли меню — буфер закрылся, и наоборот
    // one popup at a time: opening the menu closes the clipboard, and vice versa
    // меню приложений выезжает с пружинкой (spatial), уезжает — emphasized, как в Launcher.qml
    // the app menu slides out with a spring (spatial) and away with emphasized, as in Launcher.qml
    pub fn launcher_to(&mut self, open: bool) {
        self.launcher = open;
        crate::motion::go(&mut self.launcher_k, if open { 1.0 } else { 0.0 });
    }

    // монитор системы: выезд spatial, уезд emphasized / the system monitor: spatial out, emphasized away
    pub fn monitor_to(&mut self, open: bool) {
        if self.monitor == open && (self.monitor_k.value() - if open { 1.0 } else { 0.0 }).abs() < 0.001 {
            return;
        }
        self.monitor = open;
        crate::motion::go(&mut self.monitor_k, if open { 1.0 } else { 0.0 });
    }

    pub fn close_all(&mut self) {
        self.launcher_to(false);
        self.clip = false;
        crate::motion::go(&mut self.clip_k, 0.0);
        self.calc = false;
        crate::motion::go(&mut self.calc_k, 0.0);
        self.menu = None;
        self.menu_sub = None;
        crate::motion::go(&mut self.menu_k, 0.0);
        self.quick = None;
        crate::motion::go(&mut self.quick_k, 0.0);
        self.pop = None;
        crate::motion::go(&mut self.pop_k, 0.0);
        self.monitor_to(false);
        crate::notif::center_closed_quietly();
        self.dash = false;
        self.dash_pinned = false;
        crate::motion::go(&mut self.dash_k, 0.0);
    }
}

// над чем сейчас курсор — для подсветки кнопок. Ключ — любое имя кнопки
// what the cursor is over right now, for button highlights. The key is any button name
pub struct Hover {
    on: HashSet<String>,
}

impl Service for Hover {
    fn new() -> Self {
        Hover { on: HashSet::new() }
    }

    fn interval() -> Duration {
        Duration::from_secs(3600)
    }
}

impl Hover {
    pub fn is(&self, id: &str) -> bool {
        self.on.contains(id)
    }

    // курсор над чем-нибудь из группы (по началу имени) / the cursor is over something in a group (by name prefix)
    pub fn any_prefix(&self, prefix: &str) -> bool {
        self.on.iter().any(|x| x.starts_with(prefix))
    }

    pub fn set(id: &str, inside: bool) {
        let mut h = Hover::write();
        if inside {
            h.on.insert(id.to_string());
        } else {
            h.on.remove(id);
        }
    }
}
