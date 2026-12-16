#[cfg(target_env = "gnu")] // skip glibc tuning if there is no glibc
mod allocator;
mod animation;
mod app;
mod changes;
mod chord;
mod compositor;
mod dbus;
mod exit;
mod feel;
mod files;
mod frame_cap;
mod frame;
mod full;
mod graphics;
mod input;
mod ipc;
mod layer_window;
mod macros;
mod monitor;
mod placement;
mod process;
mod safe;
mod scale;
mod services;
mod style;
// prismshell (patch 53): the shell switches the per-second frame summary on and off at runtime
pub mod timing;
mod wayland;
mod widgets;
mod window;

pub use animation::{Animation, Blend, Easing, request_frame};
pub use feel::{feel_on, set_feel};
pub use app::App;
pub use dbus::{Argument, Bus, Method, Signal, Value};
pub use exit::{connection_broke, exit_now};
pub use files::watch_file;
pub use frame_cap::{max_fps, set_max_fps};
pub use full::{Full, Own, Round};
pub use style::{radius_equal, set_radius_equal, set_radius_family, radius_family};
pub use graphics::{Cap, Color, Gradient, Weight};
pub use graphics::text_svg_path;
// prismshell (patch 26)
pub use graphics::font::set_fallbacks as set_fallback_fonts;
pub use services::set_icon_theme;
// prismshell: маленькая копия картинки для подсчёта цветов / a small copy of an image for counting colours
pub use graphics::image::sample as sample_image;
pub use graphics::image::read_rgba as read_image_rgba;
pub use graphics::icon::{IconData, parse as parse_icon};
pub use input::cursor_names::{
    Crosshair, Default, Grab, Grabbing, Move, NotAllowed, Pointer, ResizeBottom, ResizeBottomLeft,
    ResizeBottomRight, ResizeHorizontal, ResizeLeft, ResizeRight, ResizeTop, ResizeTopLeft,
    ResizeTopRight, ResizeVertical, Text, Wait,
};
pub use input::{Button, Cursor, Key, Point, Scroll};
pub use ipc::{IpcCall, ipc_socket};
pub use layer_window::{
    Horizontal, InputArea, Keyboard, Layer, LayerWindow, Margin, Vertical, WindowSize, Zone,
};
pub use monitor::Monitor;
pub use placement::{Align, Center, End, Justify, Padding, Size, Start};
pub use process::{lines, output, spawn};
pub use services::{
    AccessPoint, Action, Apps, Audio, Battery, Bluetooth, BluetoothDevice, Brightness, Cpu,
    DesktopAction, DesktopApp, Link, Lock, Media, MediaPlayer, Memory, Network, Notification, Notifications,
    Palette, Pam, PamConfig, PamError, PamMessage, PamMessageKind, PamResult, Service, Urgency,
    Workspace, Workspaces,
};
pub use style::{Fill, Image, Mask, Radius, Shadow};
pub use widgets::{
    Arc, Canvas, Circle, Column, Line, Path, Rectangle, Row, ScrollArea, Shape, Stack, SvgIcon, Text,
    TextInput, Widget, set_input_font,
};

pub use placement::Justify::{SpaceAround, SpaceBetween, SpaceEvenly};
pub use placement::Size::Parent;
pub use window::{Window, close_window, open_window, window_size};
// prismshell (patch 32)
pub use chord::{Chord, Held, grab_keys, held, keyboard_window, last_chord, text_focused, unfocus_text};
