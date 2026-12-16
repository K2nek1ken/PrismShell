use std::fs;
use std::io::Write;
use std::os::unix::net::{UnixListener, UnixStream};
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction, generic::Generic,
};

use crate::ipc::{IpcCall, IpcHandlers, ipc_socket};

use super::WaylandState;

pub fn insert(handle: &LoopHandle<'static, WaylandState>, handlers: IpcHandlers) {
    let source = Generic::new(listen(), Interest::READ, Mode::Level);

    handle
        .insert_source(source, move |_, listener, state| {
            // a failed call only loses that call, the shell keeps running
            if let Ok((stream, _)) = listener.accept() {
                answer(stream, &handlers);

                state.request_frames();
            }

            Ok(PostAction::Continue)
        })
        .expect("failed to insert ipc socket");
}

fn listen() -> UnixListener {
    let path = ipc_socket();

    // a socket that still answers belongs to another running shell
    /*
     * prismshell (patch 56): a restart starts the new shell while the old one may still be closing, so it waits up to 3 s for
     * the old one to let go; one that is truly still running is not a crash: say so and leave quietly (it used to panic)
     */
    let mut waited = 0;
    while UnixStream::connect(&path).is_ok() {
        if waited >= 30 {
            eprintln!("amane: another shell is already running on {}, leaving", path.display());
            crate::exit::exit_now(0);
        }
        std::thread::sleep(Duration::from_millis(100));
        waited += 1;
    }

    // what is left is a leftover file from a shell that did not exit cleanly
    let _ = fs::remove_file(&path);

    let listener = UnixListener::bind(&path).expect("failed to create ipc socket");

    // the event loop only wakes this up when a client is waiting, so accept must never block
    listener
        .set_nonblocking(true)
        .expect("failed to make ipc socket non-blocking");

    listener
}

fn answer(mut stream: UnixStream, handlers: &IpcHandlers) {
    // a client that never finishes sending must not freeze the shell
    let timeout = Some(Duration::from_secs(1));

    if stream.set_read_timeout(timeout).is_err() {
        return;
    }

    let Ok(call) = IpcCall::read(&stream) else {
        return;
    };

    let reply = handlers.run(&call);

    let _ = stream.write_all(reply.as_bytes());
}
