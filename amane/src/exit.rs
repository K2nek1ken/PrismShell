use std::ffi::c_int;
use std::io::Write;

unsafe extern "C" {
    fn _exit(code: c_int) -> !;
}

/*
 * prismshell (patch 59): leaves the process at once, without running exit handlers. std::process::exit runs them while
 * the other threads are still going (the gpu driver, the sound server's loop, d-bus), and a thread that touches
 * something the handlers just tore down crashes the shell on its way out (SIGSEGV, SIGABRT, "corrupted
 * double-linked list"); the guard then logged an ordinary exit or a lost gpu as a crash. Everything the shell has to
 * save is already written when this is called, and the log lines go out first
 */
// PrismShell (patch 68): the loop ended because the connection broke (a protocol error, a socket error), not because the
// compositor asked: the shell leaves with a code of its own so its guard brings it back up instead of taking it as a clean exit
static CONNECTION_BROKE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub(crate) fn note_connection_broke() {
    CONNECTION_BROKE.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn connection_broke() -> bool {
    CONNECTION_BROKE.load(std::sync::atomic::Ordering::Relaxed)
}

pub fn exit_now(code: i32) -> ! {
    let _ = std::io::stderr().flush();
    let _ = std::io::stdout().flush();

    unsafe { _exit(code) }
}
