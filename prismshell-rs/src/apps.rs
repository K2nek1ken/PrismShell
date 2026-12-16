// менеджеры как отдельные приложения: обычные окна со своим именем (prismshell-wifi, prismshell-bt…), поэтому на них
// работают все правила окон mango (плавающее, размер, страница), они есть в таскбаре, переключаются, сворачиваются.
// Внутри — тот же код страниц, что во всплывашках, но шире: у сети и Bluetooth список слева, подробности справа.
// Открыть: кнопка «окно» в заголовке всплывашки, пункт «открыть окном» в меню кнопки панели,
// `prismshell ipc open wifi|bt|audio|notifs|power` или ярлык в меню приложений (их ставит build.sh)
// managers as separate apps: regular windows with their own names (prismshell-wifi, prismshell-bt…), so every mango window rule
// applies to them (floating, size, page), they're in the taskbar, they switch and minimise.
// Inside: the same page code as the popups, just wider: for the network and Bluetooth the list is on the left, details on the right.
// Open: the "window" button in a popup's header, "open as a window" in a bar button's menu,
// `prismshell ipc open wifi|bt|audio|notifs|power` or a launcher entry (build.sh installs them)

use std::cell::Cell;

use amane::{Center, Key, Parent, Rectangle, Service, Window, close_window, open_window};

use crate::bt::Bt;
use crate::l10n::t;
use crate::net::{self, Net};
use crate::state::Ui;
use crate::theme::Theme;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum App {
    Wifi,
    Bt,
    Audio,
    Notifs,
    Power,
    Vpn,
}

impl App {
    pub fn id(self) -> &'static str {
        match self {
            App::Wifi => "prismshell-wifi",
            App::Bt => "prismshell-bt",
            App::Audio => "prismshell-audio",
            App::Notifs => "prismshell-notifs",
            App::Power => "prismshell-power",
            App::Vpn => "prismshell-vpn",
        }
    }

    fn title(self) -> &'static str {
        match self {
            App::Wifi => t("Сеть"),
            App::Bt => "Bluetooth",
            App::Audio => t("Звук"),
            App::Notifs => t("Уведомления"),
            App::Power => t("Питание"),
            App::Vpn => "VPN",
        }
    }

    pub fn parse(s: &str) -> Option<App> {
        Some(match s {
            "wifi" | "net" | "network" => App::Wifi,
            "bt" | "bluetooth" => App::Bt,
            "audio" | "sound" => App::Audio,
            "notifs" | "notifications" => App::Notifs,
            "power" | "battery" => App::Power,
            "vpn" => App::Vpn,
            _ => return None,
        })
    }

    fn view(self) -> fn() -> Window {
        match self {
            App::Wifi => || window(App::Wifi),
            App::Bt => || window(App::Bt),
            App::Audio => || window(App::Audio),
            App::Notifs => || window(App::Notifs),
            App::Power => || window(App::Power),
            App::Vpn => || window(App::Vpn),
        }
    }
}

pub fn open(app: App) {
    crate::barpop::close();
    crate::launcher::close();
    match app {
        App::Wifi => {
            net::refresh();
            // справа сразу подробности текущей сети / details of the current network on the right right away
            let cur = {
                let n = Net::read();
                if n.info_for.is_empty() { net::current(&n).filter(|w| w.saved).map(|w| w.ssid.clone()) } else { None }
            };
            if let Some(s) = cur {
                net::open_info(&s);
            }
        }
        App::Bt => {
            crate::bt::refresh();
            // справа — подключённое устройство / the connected device on the right
            let cur = {
                let b = Bt::read();
                if b.info_for.is_empty() { crate::bt::connected(&b).first().map(|d| d.mac.clone()) } else { None }
            };
            if let Some(m) = cur {
                crate::bt::open_info(&m);
            }
        }
        // окно живёт долго, поэтому всплывашки не глушим — только отмечаем прочитанным
        // the window lives long, so popups aren't silenced, only marked as read
        App::Notifs => crate::notif::mark_all_read(),
        _ => {}
    }
    open_window(app.id(), app.view());
}

// ─── всплывашка знает, какое приложение за ней стоит — для кнопки «окно» в заголовке ───
// ─── a popup knows which app stands behind it, for the "window" button in its header ───
thread_local! {
    static POPUP_APP: Cell<Option<App>> = const { Cell::new(None) };
}

pub fn set_popup(app: Option<App>) {
    POPUP_APP.with(|c| c.set(app));
}

pub fn popup_app() -> Option<App> {
    POPUP_APP.with(|c| c.get())
}

fn window(app: App) -> Window {
    // композитор ещё не сказал размер — рисуем как для обычного / the compositor hasn't given a size yet: draw for the usual one
    // размер интерфейса (ui::zoomed): строим в логическом размере / the interface size (ui::zoomed): lay out at the logical size
    let zk = crate::ui::zoom_k();
    let (ww, wh) = crate::ui::window_size_or((760.0, 560.0));
    let (full_w, h) = (ww / zk, wh / zk);
    // развёрнутое на весь экран окно не растягивает строки на весь монитор: содержимое не шире своей меры и стоит по центру
    // a window spread over the whole screen doesn't stretch its rows across the monitor: the content keeps its measure, centred
    let w = full_w.min(match app { App::Wifi | App::Bt | App::Vpn => f32::MAX, _ => 820.0 });
    // полноценные менеджеры — «квадратная» семья, как настройки (неко, 13.11) / the full managers are the "square" family, like the
    // settings (neko, 13 Nov)
    amane::set_radius_family(Some(crate::parts::family_radius(crate::parts::Sz::of(h))));
    let th = Theme::read();
    set_popup(None);
    let content: Rectangle = match app {
        // свои окна по образцу KDE (devwin.rs) / their own windows after KDE (devwin.rs)
        App::Wifi if w >= 640.0 => crate::devwin::net_view(&th, w, h),
        App::Bt if w >= 640.0 => crate::devwin::bt_view(&th, w, h),
        App::Wifi => {
            let ui = Ui::read();
            crate::qs::wifi(&th, &ui, w, h)
        }
        App::Bt => crate::qs::bluetooth(&th, w, h),
        App::Audio => crate::qs::audio(&th, w, h),
        App::Notifs => crate::notif::center(&th, w, h),
        App::Power => crate::qs::battery(&th, w, h),
        // своё окно с разделами, а не вытянутый мини-менеджер (vpnwin.rs) / its own window with sections, not a stretched
        // mini-manager (vpnwin.rs)
        App::Vpn => crate::vpnwin::view(&th, w, h),
    };
    let id = app.id();
    Window::new()
        .title(app.title())
        .app_id(id)
        .size(if matches!(app, App::Vpn | App::Wifi | App::Bt) { 1000.0 } else { 760.0 }, if matches!(app, App::Vpn | App::Wifi | App::Bt) { 640.0 } else { 560.0 })
        .on_key(move |k| {
            if k == Key::Escape {
                close_window(id);
            }
        })
        .child(Rectangle::new().width(Parent).height(Parent).fill(th.frame.c()).align_child(amane::Start, amane::Start)
            .on_move(move |p| crate::barpop::track_window_pointer(id, p.x, p.y))
            .child(crate::ui::zoomed(full_w, h, zk, Rectangle::new().width(full_w).height(h).align_child(Center, amane::Start).child(content))))
}
