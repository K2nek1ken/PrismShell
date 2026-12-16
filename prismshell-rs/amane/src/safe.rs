use std::panic::{self, AssertUnwindSafe};

/*
 * prismshell (patch 38): a panic in one view, one input handler or one ipc call
 * costs that frame or that call, not the whole shell. The panic itself is
 * still reported by the panic hook (stderr, and prismshell's crash log), and
 * the read guards the failed code held are dropped while unwinding, so
 * nothing stays locked behind it
 */
pub(crate) fn guarded<T>(f: impl FnOnce() -> T) -> Option<T> {
    panic::catch_unwind(AssertUnwindSafe(f)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_becomes_none() {
        let prev = panic::take_hook();
        panic::set_hook(Box::new(|_| {}));
        let failed: Option<u8> = guarded(|| panic!("a failed view"));
        panic::set_hook(prev);

        assert_eq!(failed, None);
        assert_eq!(guarded(|| 7), Some(7));
    }
}
