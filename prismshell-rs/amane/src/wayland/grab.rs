// prismshell (patch 32): перехват клавиш окном — keyboard-shortcuts-inhibit / a window's key grab via keyboard-shortcuts-inhibit

use std::mem;
use std::sync::PoisonError;

use smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::{
    zwp_keyboard_shortcuts_inhibit_manager_v1::{self, ZwpKeyboardShortcutsInhibitManagerV1},
    zwp_keyboard_shortcuts_inhibitor_v1::{self, ZwpKeyboardShortcutsInhibitorV1},
};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};

use crate::chord::GRABS;

use super::WaylandState;

impl WaylandState {
    pub fn apply_grabs(&mut self) {
        let requests = mem::take(&mut *GRABS.lock().unwrap_or_else(PoisonError::into_inner));
        // окна, которых больше нет, перехват не держат / windows that are gone hold no grab
        self.inhibitors.retain(|(surface, inhibitor)| {
            let alive = surface.is_alive();
            if !alive {
                inhibitor.destroy();
            }
            alive
        });
        let Some(manager) = self.shortcuts_inhibit.clone() else {
            return;
        };
        let Some(seat) = self.seat.seats().next() else {
            return;
        };
        for (name, on) in requests {
            let surfaces: Vec<_> = self.windows.iter().filter(|w| w.view.shows(name)).map(|w| w.role.wl_surface().clone()).collect();
            for surface in surfaces {
                let held = self.inhibitors.iter().position(|(s, _)| *s == surface);
                match (on, held) {
                    (true, None) => {
                        let inhibitor = manager.inhibit_shortcuts(&surface, &seat, &self.qh, ());
                        self.inhibitors.push((surface, inhibitor));
                    }
                    (false, Some(i)) => {
                        let (_, inhibitor) = self.inhibitors.remove(i);
                        inhibitor.destroy();
                    }
                    _ => {}
                }
            }
        }
    }
}

// ни менеджер, ни перехват ничего важного не присылают / neither the manager nor the inhibitor sends anything that matters
impl Dispatch<ZwpKeyboardShortcutsInhibitManagerV1, ()> for WaylandState {
    fn event(_: &mut Self, _: &ZwpKeyboardShortcutsInhibitManagerV1, _: zwp_keyboard_shortcuts_inhibit_manager_v1::Event, _: &(),
             _: &Connection, _: &QueueHandle<Self>) {
    }
}

impl Dispatch<ZwpKeyboardShortcutsInhibitorV1, ()> for WaylandState {
    fn event(_: &mut Self, _: &ZwpKeyboardShortcutsInhibitorV1, _: zwp_keyboard_shortcuts_inhibitor_v1::Event, _: &(),
             _: &Connection, _: &QueueHandle<Self>) {
    }
}
