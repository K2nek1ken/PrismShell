mod compositor;
mod dropped;
mod grab;
mod keyboard;
mod layer;
mod lock;
mod normal;
mod output;
mod pointer;
mod redraw;
mod scale;
mod seat;
mod socket;
mod surface;
mod update;
mod wake;
mod windows;

use smithay_client_toolkit::reexports::protocols::wp::{
    fractional_scale::v1::client::wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    viewporter::client::wp_viewporter::WpViewporter,
};
use smithay_client_toolkit::{
    compositor::CompositorState,
    data_device_manager::{DataDeviceManagerState, data_device::DataDevice},
    delegate_dispatch2, delegate_registry,
    output::OutputState,
    reexports::{calloop::EventLoop, calloop_wayland_source::WaylandSource},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{SeatState, pointer::ThemedPointer},
    session_lock::{SessionLock, SessionLockState},
    shell::{wlr_layer::LayerShell, xdg::XdgShell},
    shm::{Shm, ShmHandler},
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard::WlKeyboard, wl_surface::WlSurface},
};

use crate::ipc::IpcHandlers;
use crate::scale::ScaleFactor;
use crate::window::NamedWindow;
use crate::{Cursor, LayerWindow, Monitor};

use surface::{OpenWindow, View};

struct WaylandState {
    // every window has its own layer surface and gpu, and is dropped before the connection
    windows: Vec<OpenWindow>,

    // each of these gets a window on every monitor, including ones plugged in later
    per_monitor: Vec<fn(&Monitor) -> LayerWindow>,

    scale_factor: ScaleFactor,

    // keys do not say which window they are for, so the window that has focus is kept
    keyboard_focus: Option<WlSurface>,

    registry: RegistryState,
    output: OutputState,
    seat: SeatState,

    // kept so new windows can be made while the shell runs
    compositor: CompositorState,
    layer_shell: LayerShell,
    xdg_shell: XdgShell,
    shm: Shm,

    // both are needed for fractional scales like 1.25, none when the compositor lacks one
    fractional_scale: Option<WpFractionalScaleManagerV1>,
    viewporter: Option<WpViewporter>,

    /*
     * the lock screen's view, what asks the compositor for a lock (kept, so
     * the session can be locked again), and the lock while the session is locked
     */
    lock_view: Option<fn(&Monitor) -> LayerWindow>,
    lock_state: Option<SessionLockState>,
    session_lock: Option<SessionLock>,
    connection: Connection,

    // kept so they can be released when the mouse or keyboard is unplugged
    pointer_device: Option<ThemedPointer<()>>,
    keyboard_device: Option<WlKeyboard>,

    // prismshell (patch 41): key repeat needs the event loop; a keyboard announced before the loop exists waits here for it
    loop_handle: Option<smithay_client_toolkit::reexports::calloop::LoopHandle<'static, WaylandState>>,
    keyboard_seat: Option<wayland_client::protocol::wl_seat::WlSeat>,

    // files dragged in from other programs, none when the compositor lacks it
    data_device_manager: Option<DataDeviceManagerState>,
    data_device: Option<DataDevice>,

    // prismshell (patch 60): whether the shell told the compositor it takes the drag now under the pointer
    drag_accepts: bool,

    // what the pointer was last set to on one of the windows, none after it leaves
    cursor_shown: Option<Cursor>,

    // prismshell (patch 32): the modifiers held now, the keymap for the first layout's keys, and the key grabs
    modifiers: smithay_client_toolkit::seat::keyboard::Modifiers,
    keymap: Option<xkbcommon::xkb::Keymap>,
    shortcuts_inhibit: Option<smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibit_manager_v1::ZwpKeyboardShortcutsInhibitManagerV1>,
    inhibitors: Vec<(WlSurface, smithay_client_toolkit::reexports::protocols::wp::keyboard_shortcuts_inhibit::zv1::client::zwp_keyboard_shortcuts_inhibitor_v1::ZwpKeyboardShortcutsInhibitorV1)>,

    qh: QueueHandle<WaylandState>,

    running: bool,
}

// the state is dropped before the event loop, which holds the connection the gpu draws through
pub struct WaylandApp {
    state: WaylandState,

    event_loop: EventLoop<'static, WaylandState>,
}

impl WaylandApp {
    pub fn new(
        views: Vec<fn() -> LayerWindow>,
        normal_views: Vec<NamedWindow>,
        per_monitor: Vec<fn(&Monitor) -> LayerWindow>,
        lock_view: Option<fn(&Monitor) -> LayerWindow>,
        handlers: Option<IpcHandlers>,
        scale_factor: ScaleFactor,
    ) -> Self {
        let connection = connect();

        let (globals, event_queue) =
            registry_queue_init(&connection).expect("failed to discover Wayland globals");

        let qh = event_queue.handle();

        let compositor =
            CompositorState::bind(&globals, &qh).expect("failed to bind wl_compositor");

        let layer_shell = LayerShell::bind(&globals, &qh).expect("failed to bind wlr-layer-shell");

        let xdg_shell = XdgShell::bind(&globals, &qh).expect("failed to bind xdg-shell");

        let shm = Shm::bind(&globals, &qh).expect("failed to bind wl_shm");

        let fractional_scale = globals.bind(&qh, 1..=1, ()).ok();
        let viewporter = globals.bind(&qh, 1..=1, ()).ok();

        let data_device_manager = DataDeviceManagerState::bind(&globals, &qh).ok();

        // prismshell (patch 32): none when the compositor can't pass its shortcuts to a window
        let shortcuts_inhibit = globals.bind(&qh, 1..=1, ()).ok();

        // windows per monitor are opened once the compositor describes each monitor
        let mut state = WaylandState {
            windows: Vec::new(),

            per_monitor,

            scale_factor,

            keyboard_focus: None,

            registry: RegistryState::new(&globals),
            output: OutputState::new(&globals, &qh),
            seat: SeatState::new(&globals, &qh),

            compositor,
            layer_shell,
            xdg_shell,
            shm,

            fractional_scale,
            viewporter,

            lock_view,
            lock_state: None,
            session_lock: None,
            connection: connection.clone(),

            pointer_device: None,
            cursor_shown: None,
            keyboard_device: None,
            loop_handle: None,
            keyboard_seat: None,

            modifiers: Default::default(),
            keymap: None,
            shortcuts_inhibit,
            inhibitors: Vec::new(),

            data_device_manager,
            data_device: None,
            drag_accepts: false,

            qh,

            running: true,
        };

        for view in views {
            state.open(View::Plain(view), None);
        }

        for (name, view) in normal_views {
            state.open_normal(name, view);
        }

        if lock_view.is_some() {
            state.lock_state = Some(SessionLockState::new(&globals, &state.qh));
        }

        // a Lock::start before run() has no event loop to wake yet
        state.start_lock_if_asked();

        let event_loop = EventLoop::try_new().expect("failed to create event loop");

        WaylandSource::new(connection, event_queue)
            .insert(event_loop.handle())
            .expect("failed to insert Wayland source");

        if let Some(handlers) = handlers {
            socket::insert(&event_loop.handle(), handlers);
        }

        wake::insert(&event_loop.handle());

        // prismshell (patch 41): now the keyboard can be made with key repeat
        state.loop_handle = Some(event_loop.handle());
        if let Some(seat) = state.keyboard_seat.take() {
            let qh = state.qh.clone();
            state.make_keyboard(&qh, seat);
        }

        Self { state, event_loop }
    }

    pub fn run(&mut self) {
        let mut wait = None;
        while self.state.running {
            // prismshell (patch 28): the compositor closing the connection (logging out, mango quitting) ends the loop quietly
            // instead of a panic, which looked like a crash in the log and in coredumps
            if let Err(e) = self.event_loop.dispatch(wait, &mut self.state) {
                eprintln!("amane: the compositor closed the connection ({e}), exiting");
                crate::exit::note_connection_broke();
                break;
            }

            // PrismShell (patch 68): a protocol error doesn't reach us as an error. wayland-client drops it in dispatch_pending and
            // calloop-wayland-source drops it in flush, so the loop spun at full speed and libwayland printed "Protocol error 0 on
            // object …" every round, until the log filled $XDG_RUNTIME_DIR (ram) and every start died on its first eprintln
            // (crash.log, 9 Dec). The connection is dead after one, so leave once, quietly
            if let Some(e) = self.state.connection.protocol_error() {
                eprintln!(
                    "amane: protocol error {} on {}@{} ({}), exiting",
                    e.code, e.object_interface, e.object_id, e.message
                );
                crate::exit::note_connection_broke();
                break;
            }

            // prismshell (patch 19): frames the compositor asked for are drawn between rounds, so other sources get their turn
            wait = self.state.redraw_due();

            // prismshell: raised windows are remade between rounds, never in the middle of drawing
            self.state.reopen_raised();
        }
    }
}

impl ProvidesRegistryState for WaylandState {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }

    registry_handlers![OutputState, SeatState];
}

// the cursor theme fallback draws its icons into shared memory
impl ShmHandler for WaylandState {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

fn connect() -> Connection {
    let connection = Connection::connect_to_env().expect("failed to connect to Wayland");
    // prismshell (patch 73): for wl_display.sync after hiding a layer window (update.rs)
    DISPLAY.with(|d| *d.borrow_mut() = Some(connection.display()));
    connection
}

thread_local! {
    pub(crate) static DISPLAY: std::cell::RefCell<Option<wayland_client::protocol::wl_display::WlDisplay>> =
        const { std::cell::RefCell::new(None) };
}

delegate_registry!(WaylandState);

delegate_dispatch2!(WaylandState);
