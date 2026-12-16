use std::ffi::{c_int, c_ulong};
use std::io::Read;
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use smithay_client_toolkit::data_device_manager::{
    WritePipe,
    data_device::DataDeviceHandler,
    data_offer::{DataOfferHandler, DragOffer},
    data_source::DataSourceHandler,
};
use wayland_client::{
    Connection, QueueHandle,
    protocol::{
        wl_data_device::WlDataDevice, wl_data_device_manager::DndAction,
        wl_data_source::WlDataSource, wl_surface::WlSurface,
    },
};

use super::WaylandState;

// file managers offer dragged files as a list of file:// links
const URI_LIST: &str = "text/uri-list";

// prismshell (patch 60): how long and how much of the list the shell waits for from the program that holds the files
const LIST_WAIT: Duration = Duration::from_millis(1500);
const LIST_LIMIT: usize = 1024 * 1024;

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

unsafe extern "C" {
    fn poll(fds: *mut PollFd, count: c_ulong, timeout: c_int) -> c_int;
}

const POLLIN: i16 = 1;

impl DataDeviceHandler for WaylandState {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        x: f64,
        y: f64,
        surface: &WlSurface,
    ) {
        // a new drag starts undecided: the first answer is always sent
        self.drag_accepts = false;

        self.answer_drag(surface, x, y, true);
    }

    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        self.drag_accepts = false;
    }

    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        // the pointer may have moved from a place that takes the files to one that does not, and back
        let Some(surface) = self.drag_offer().map(|offer| offer.surface) else {
            return;
        };

        self.answer_drag(&surface, x, y, false);
    }

    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}

    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        let accepted = std::mem::take(&mut self.drag_accepts);

        let Some(offer) = self.drag_offer() else {
            return;
        };

        /*
         * prismshell (patch 60): finish is only allowed after a mime type was accepted and the compositor picked an
         * action; anything else is a protocol error and the compositor drops the connection, which ends the shell.
         * wlroots only sends the drop for accepted offers, but other compositors send it for every one
         */
        if !accepted || offer.selected_action.is_empty() {
            offer.destroy();

            return;
        }

        let Ok(mut pipe) = offer.receive(String::from(URI_LIST)) else {
            offer.destroy();

            return;
        };

        // the receive request has to reach the other program before it can write anything
        let _ = self.connection.flush();

        /*
         * prismshell (patch 60): this used to read until the other program closed the pipe, with no limit: a program
         * that is slow, stuck or never writes froze the whole shell (every window and the guard's ping with it).
         * Now it waits a moment and takes a bounded list
         */
        let list = read_list(&mut pipe);

        offer.finish();
        offer.destroy();

        let Some(list) = list else {
            return;
        };

        let files = parse(&list);

        if files.is_empty() {
            return;
        }

        let surface = offer.surface.clone();

        let Some(window) = self.window(&surface) else {
            return;
        };

        let x = offer.x as f32;
        let y = offer.y as f32;

        if window.pointer.drop_files(x, y, files) {
            self.request_frame_on(&surface);
        }
    }
}

// only drags into amane are handled, so the offer's choices need no answer
impl DataOfferHandler for WaylandState {
    fn source_actions(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }

    fn selected_action(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &mut DragOffer,
        _: DndAction,
    ) {
    }
}

// amane never offers data of its own
impl DataSourceHandler for WaylandState {
    fn accept_mime(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: Option<String>,
    ) {
    }

    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataSource,
        _: String,
        _: WritePipe,
    ) {
    }

    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}

    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

impl WaylandState {
    fn drag_offer(&self) -> Option<DragOffer> {
        self.data_device.as_ref()?.data().drag_offer()
    }

    /*
     * prismshell (patch 60): the drag is taken only where the shell has something to do with the files; everywhere else
     * it is turned down, so the pointer shows it can't be dropped, and the shell never reads or finishes an offer
     * that nothing here would use. `first` sends the answer even when it did not change
     */
    fn answer_drag(&mut self, surface: &WlSurface, x: f64, y: f64, first: bool) {
        let Some(offer) = self.drag_offer() else {
            return;
        };

        let has_files = offer.with_mime_types(|types| types.iter().any(|kind| kind == URI_LIST));

        let takes = has_files
            && self
                .window(surface)
                .is_some_and(|window| window.pointer.can_drop(x as f32, y as f32));

        if !first && takes == self.drag_accepts {
            return;
        }

        self.drag_accepts = takes;

        if !takes {
            offer.accept_mime_type(offer.serial, None);

            return;
        }

        offer.accept_mime_type(offer.serial, Some(String::from(URI_LIST)));
        offer.set_actions(DndAction::Copy, DndAction::Copy);
    }
}

// the list of links, or none when the other program is too slow, writes too much or the pipe breaks
fn read_list(pipe: &mut impl ReadFd) -> Option<String> {
    let fd = pipe.raw();

    let started = Instant::now();

    let mut data = Vec::new();

    let mut chunk = [0u8; 4096];

    loop {
        let left = LIST_WAIT.checked_sub(started.elapsed())?;

        let mut wait = PollFd {
            fd,
            events: POLLIN,
            revents: 0,
        };

        let millis = left.as_millis().clamp(1, i32::MAX as u128) as c_int;

        let ready = unsafe { poll(&mut wait, 1, millis) };

        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }

            return None;
        }

        // nothing came in time
        if ready == 0 {
            return None;
        }

        match pipe.read(&mut chunk) {
            Ok(0) => break,

            Ok(count) => {
                data.extend_from_slice(&chunk[..count]);

                if data.len() > LIST_LIMIT {
                    return None;
                }
            }

            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}

            Err(_) => return None,
        }
    }

    Some(String::from_utf8_lossy(&data).into_owned())
}

// the pipe the data comes through: something to read and a descriptor to wait on
trait ReadFd: Read {
    fn raw(&self) -> c_int;
}

impl<T: Read + AsRawFd> ReadFd for T {
    fn raw(&self) -> c_int {
        self.as_raw_fd()
    }
}

// one link per line, lines starting with # are comments
fn parse(list: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();

    for line in list.lines() {
        let line = line.trim();

        let Some(path) = line.strip_prefix("file://") else {
            continue;
        };

        // a host may come before the path, like file://laptop/home
        let Some(start) = path.find('/') else {
            continue;
        };

        files.push(PathBuf::from(decode(&path[start..])));
    }

    files
}

// spaces and other special letters arrive as %20 and the like
fn decode(text: &str) -> String {
    let bytes = text.as_bytes();

    let mut decoded = Vec::new();

    let mut index = 0;

    while index < bytes.len() {
        let escaped = bytes[index] == b'%' && index + 2 < bytes.len();

        let value = if escaped {
            std::str::from_utf8(&bytes[index + 1..index + 3])
                .ok()
                .and_then(|hex| u8::from_str_radix(hex, 16).ok())
        } else {
            None
        };

        let Some(value) = value else {
            decoded.push(bytes[index]);
            index += 1;

            continue;
        };

        decoded.push(value);
        index += 3;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_list_that_is_closed_after_writing() {
        let (mut reader, mut writer) = std::io::pipe().unwrap();

        std::io::Write::write_all(&mut writer, b"file:///tmp/a\r\n").unwrap();

        drop(writer);

        assert_eq!(read_list(&mut reader).as_deref(), Some("file:///tmp/a\r\n"));
    }

    // a program that never writes or closes must not hold the shell for good
    #[test]
    fn gives_up_on_a_silent_source() {
        let (mut reader, _writer) = std::io::pipe().unwrap();

        let started = Instant::now();

        assert_eq!(read_list(&mut reader), None);

        assert!(started.elapsed() < LIST_WAIT + Duration::from_millis(500));
    }

    #[test]
    fn gives_up_on_a_list_that_is_too_big() {
        let (mut reader, writer) = std::io::pipe().unwrap();

        let feeder = std::thread::spawn(move || {
            let mut writer = writer;
            let block = [b'a'; 65536];

            for _ in 0..40 {
                if std::io::Write::write_all(&mut writer, &block).is_err() {
                    break;
                }
            }
        });

        assert_eq!(read_list(&mut reader), None);

        drop(reader);

        let _ = feeder.join();
    }

    #[test]
    fn parses_uri_list() {
        let list = "# from a file manager\r\nfile:///home/me/My%20Clip.mov\r\nfile://host/tmp/a%2\r\nhttps://x\r\n";

        let files = parse(list);

        assert_eq!(
            files,
            [
                PathBuf::from("/home/me/My Clip.mov"),
                PathBuf::from("/tmp/a%2")
            ]
        );
    }
}
