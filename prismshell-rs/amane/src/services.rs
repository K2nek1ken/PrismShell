mod apps;
mod audio;
mod battery;
mod bluetooth;
mod brightness;
mod cpu;
mod lock;
mod media;
mod memory;
mod network;
mod notifications;
mod palette;
mod pam;
pub mod store;
mod worker;
mod workspace;
mod workspaces;
mod write;

use std::any::TypeId;
use std::sync::{PoisonError, RwLockReadGuard, TryLockError};
use std::thread;
use std::time::Duration;

use crate::changes;

pub use apps::{Apps, DesktopAction, DesktopApp};
pub use apps::set_icon_theme;
pub use audio::Audio;
pub use battery::Battery;
pub use bluetooth::{Bluetooth, BluetoothDevice};
pub use brightness::Brightness;
pub use cpu::Cpu;
pub use lock::Lock;
pub use media::{Media, MediaPlayer};
pub use memory::Memory;
pub use network::{AccessPoint, Link, Network};
pub use notifications::{Action, Notification, Notifications, Urgency};
pub use palette::Palette;
pub use pam::{Pam, PamConfig, PamError, PamMessage, PamMessageKind, PamResult};
pub use workspace::Workspace;
pub use workspaces::Workspaces;
pub use write::Write;

// prismshell (patch 38): how long a write may wait before it's taken for a deadlock
const DEADLOCK: Duration = Duration::from_secs(3);

pub trait Service: Send + Sync + Sized + 'static {
    fn new() -> Self;

    fn interval() -> Duration {
        Duration::from_secs(1)
    }

    // reads the source again and says whether anything a window shows changed
    fn update(&mut self) -> bool {
        false
    }

    /*
     * runs on the service's own thread, so waiting here never
     * freezes drawing; event-driven services replace it with their
     * own loop, and services that only change through input with
     * an empty one
     */
    fn listen() {
        loop {
            thread::sleep(Self::interval());

            let mut service = Self::write();

            // a poll that found nothing new redraws nothing
            if !service.update() {
                service.quiet();
            }
        }
    }

    fn read() -> RwLockReadGuard<'static, Self> {
        // remembered, so a later change redraws only the windows that read it
        changes::note_read(TypeId::of::<Self>());

        store::find::<Self>()
            .read()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /*
     * for input handlers: inside view() a read of the same
     * service is still held, so this would wait forever
     */
    fn write() -> Write<Self> {
        /*
         * prismshell (patch 36): a writer never queues. A queued writer makes std's RwLock turn away new reads, so a view that
         * reads the same service a second time (a helper reading the theme again inside view()) would wait for the writer,
         * which waits for the view: the whole shell froze when a setting changed at the wrong moment. So the writer tries,
         * and naps for a moment while someone is reading
         */
        let lock = store::find::<Self>();
        let started = std::time::Instant::now();
        let mut warned = false;
        let guard = loop {
            match lock.try_write() {
                Ok(guard) => break guard,
                Err(TryLockError::Poisoned(poisoned)) => break poisoned.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    /*
                     * prismshell (patch 38): nobody holds a read for seconds, so a write still waiting after 3 s waits for
                     * a read held further up its own thread, and would wait forever: the shell froze with its cursor
                     * still on screen and every shortcut dead. On the drawing thread the write panics instead; the
                     * panic unwinds the view or handler that holds the read (patch 38 catches it there), the read is
                     * dropped, and the crash log says which service it was. Other threads keep waiting and say so once
                     */
                    if started.elapsed() > DEADLOCK {
                        if thread::current().name() == Some("main") {
                            panic!("amane: a write to {} waited {} s for a read held on this same thread (a deadlock)",
                                std::any::type_name::<Self>(), DEADLOCK.as_secs());
                        }
                        if !warned {
                            warned = true;
                            eprintln!("amane: a write to {} has waited {} s for a read on another thread",
                                std::any::type_name::<Self>(), DEADLOCK.as_secs());
                        }
                    }
                    thread::sleep(Duration::from_micros(200));
                }
            }
        };

        Write {
            guard,
            quiet: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;

    #[derive(Default)]
    struct Counter(u32);

    impl Service for Counter {
        fn new() -> Self {
            Self::default()
        }

        fn listen() {}
    }

    #[test]
    fn reads_after_a_write_panicked() {
        let failed = thread::spawn(|| {
            let _counter = Counter::write();

            panic!("a write that fails halfway");
        });

        assert!(failed.join().is_err());

        assert_eq!(Counter::read().0, 0);
    }

    #[derive(Default)]
    struct Shared(u32);

    impl Service for Shared {
        fn new() -> Self {
            Self::default()
        }

        fn listen() {}
    }

    // prismshell (patch 36): a second read on the same thread while a writer waits still goes through
    #[test]
    fn a_nested_read_survives_a_waiting_writer() {
        let outer = Shared::read();
        let writer = thread::spawn(|| {
            Shared::write().0 += 1;
        });
        // the writer is trying now; a nested read must not wait for it
        thread::sleep(Duration::from_millis(30));
        let inner = Shared::read();
        assert_eq!(inner.0, outer.0);
        drop(inner);
        drop(outer);
        writer.join().expect("the writer finishes once the reads are gone");
        assert_eq!(Shared::read().0, 1);
    }
}
