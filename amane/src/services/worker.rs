use std::panic::{self, AssertUnwindSafe};
use std::sync::LazyLock;
use std::sync::mpsc::{self, Sender};
use std::thread;

type Job = Box<dyn FnOnce() + Send>;

/*
 * one thread runs the control calls input handlers ask for, in the order
 * they were asked, so a slow bus or sound server never stalls drawing
 */
static JOBS: LazyLock<Sender<Job>> = LazyLock::new(|| {
    let (sender, receiver) = mpsc::channel::<Job>();

    thread::spawn(move || {
        for job in receiver {
            // a failed call only loses that call, the thread keeps taking the next ones
            let _ = panic::catch_unwind(AssertUnwindSafe(job));
        }
    });

    sender
});

pub fn run(job: impl FnOnce() + Send + 'static) {
    JOBS.send(Box::new(job))
        .expect("failed to hand a control call to the worker");
}

/*
 * prismshell: a lane of its own for a value a slider drags (brightness, volume): its own thread, so a call stuck in the
 * shared queue (joining a network, a player that doesn't answer, a dead sound server) never holds it up, and only the
 * latest value waits: a drag no longer queues a hundred calls (neko, 16 Dec: "I still can't change the brightness")
 */
static LANES: LazyLock<std::sync::Mutex<std::collections::HashMap<&'static str, (Option<Job>, bool)>>> =
    LazyLock::new(|| std::sync::Mutex::new(std::collections::HashMap::new()));

pub fn latest(lane: &'static str, job: impl FnOnce() + Send + 'static) {
    let mut lanes = LANES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let entry = lanes.entry(lane).or_insert((None, false));
    entry.0 = Some(Box::new(job));
    if entry.1 {
        return;
    }
    entry.1 = true;
    drop(lanes);
    thread::spawn(move || loop {
        let next = {
            let mut lanes = LANES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let entry = lanes.entry(lane).or_insert((None, false));
            let job = entry.0.take();
            if job.is_none() {
                entry.1 = false;
            }
            job
        };
        let Some(job) = next else { break };
        let _ = panic::catch_unwind(AssertUnwindSafe(job));
    });
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn keeps_order_after_a_failed_call() {
        let (sender, receiver) = mpsc::channel();
        let first = sender.clone();

        run(move || first.send(1).expect("failed to report job"));
        run(|| panic!("a failed call"));
        run(move || sender.send(2).expect("failed to report job"));

        let order: Vec<i32> = receiver.iter().take(2).collect();

        assert_eq!(order, [1, 2]);
    }
}
