use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState, pointer::ThemeSpec};
use wayland_client::{Connection, QueueHandle, protocol::wl_seat::WlSeat};

use super::WaylandState;

impl WaylandState {
    /*
     * prismshell (patch 41): a held key repeats at the compositor's rate (a held Backspace erases on, an arrow walks on); the
     * keyboard waits for the event loop if it's announced before the loop exists
     */
    pub(super) fn make_keyboard(&mut self, qh: &QueueHandle<Self>, seat: WlSeat) {
        let Some(handle) = self.loop_handle.clone() else {
            self.keyboard_seat = Some(seat);
            return;
        };
        let made = self.seat.get_keyboard_with_repeat(qh, &seat, None, handle, Box::new(|state: &mut WaylandState, _, event| {
            state.key_event(event);
        }));
        match made {
            Ok(keyboard) => self.keyboard_device = Some(keyboard),
            Err(e) => eprintln!("amane: failed to get keyboard: {e}"),
        }
    }
}

impl SeatHandler for WaylandState {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => {
                // the fallback theme draws its icons on a surface of their own
                let cursor_surface = self.compositor.create_surface(qh);

                // prismshell (patch 38): a pointer the seat won't give (a replugged mouse at the wrong moment) is skipped
                let pointer = match self.seat.get_pointer_with_theme::<_, ()>(
                    qh,
                    &seat,
                    self.shm.wl_shm(),
                    cursor_surface,
                    ThemeSpec::default(),
                ) {
                    Ok(pointer) => pointer,
                    Err(e) => {
                        eprintln!("amane: failed to get pointer: {e}");
                        return;
                    }
                };

                self.pointer_device = Some(pointer);

                // files are dropped where the pointer is, so it comes with the pointer
                if let Some(manager) = &self.data_device_manager {
                    self.data_device = Some(manager.get_data_device(qh, &seat));
                }
            }

            Capability::Keyboard => self.make_keyboard(qh, seat),

            _ => {}
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: WlSeat,
        capability: Capability,
    ) {
        match capability {
            Capability::Pointer => {
                if let Some(pointer) = self.pointer_device.take() {
                    pointer.pointer().release();
                }

                self.data_device = None;
            }

            Capability::Keyboard => {
                if let Some(keyboard) = self.keyboard_device.take() {
                    keyboard.release();
                }
            }

            _ => {}
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: WlSeat) {}
}
