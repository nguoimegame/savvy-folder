//! Small pool of helper processes of the same kind, spawned on demand and reused.

use std::sync::{Condvar, Mutex};

use sfe_core::sync::lock;

struct Slots<T> {
    idle: Vec<T>,
    /// Current total count, including busy ones.
    open: usize,
}

pub(crate) struct Pool<T> {
    most: usize,
    slots: Mutex<Slots<T>>,
    returned: Condvar,
}

impl<T> Pool<T> {
    pub(crate) fn new(most: usize) -> Self {
        Self { most, slots: Mutex::new(Slots { idle: Vec::new(), open: 0 }), returned: Condvar::new() }
    }

    /// Borrows an idle process to run `work`, spawning one with `make` if needed, or waits when at
    /// capacity. Returning `None` from `work` marks it broken: drop it and spawn a new one next time.
    pub(crate) fn with<R>(&self, make: impl FnOnce() -> Option<T>, work: impl FnOnce(&mut T) -> Option<R>) -> Option<R> {
        let idle = {
            let mut slots = lock(&self.slots);
            loop {
                if let Some(item) = slots.idle.pop() {
                    break Some(item);
                }
                if slots.open < self.most {
                    slots.open += 1;
                    break None;
                }
                slots = self.returned.wait(slots).unwrap_or_else(|poisoned| poisoned.into_inner());
            }
        };
        // Spawn and run outside the lock so a slow process does not stall the others.
        let mut item = idle.or_else(make);
        let done = item.as_mut().and_then(work);
        let mut slots = lock(&self.slots);
        match item.filter(|_| done.is_some()) {
            Some(item) => slots.idle.push(item),
            None => slots.open -= 1,
        }
        self.returned.notify_one();
        done
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use std::sync::mpsc::channel;
    use std::time::Duration;

    use super::*;

    const WAIT: Duration = Duration::from_secs(5);

    #[test]
    fn a_slow_one_does_not_hold_the_others() {
        let pool = Pool::new(2);
        let (inside, entered) = channel();
        let (release, held) = channel::<()>();
        std::thread::scope(|scope| {
            let pool = &pool;
            scope.spawn(move || {
                pool.with(|| Some(()), |()| {
                    inside.send(()).unwrap();
                    held.recv_timeout(WAIT).ok()
                })
            });
            entered.recv_timeout(WAIT).unwrap();
            let (tx, rx) = channel();
            scope.spawn(move || tx.send(pool.with(|| Some(()), |()| Some(7))));
            let answer = rx.recv_timeout(Duration::from_secs(1));
            release.send(()).unwrap();
            assert_eq!(answer, Ok(Some(7)));
        });
    }

    #[test]
    fn never_opens_more_than_allowed_and_uses_them_again() {
        let pool = Pool::new(2);
        let (made, busy, peak) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    let make = || Some(made.fetch_add(1, SeqCst));
                    pool.with(make, |_| {
                        peak.fetch_max(busy.fetch_add(1, SeqCst) + 1, SeqCst);
                        std::thread::sleep(Duration::from_millis(20));
                        busy.fetch_sub(1, SeqCst);
                        Some(())
                    })
                    .unwrap();
                });
            }
        });
        assert_eq!((made.into_inner(), peak.into_inner()), (2, 2));
    }

    #[test]
    fn a_broken_one_is_replaced() {
        let pool = Pool::new(1);
        assert_eq!(pool.with(|| Some(1), |_| None::<()>), None);
        assert_eq!(pool.with(|| Some(2), |n| Some(*n)), Some(2));
        // If spawning fails, the slot remains free for next time.
        let pool = Pool::new(1);
        assert_eq!(pool.with(|| None::<i32>, |n| Some(*n)), None);
        assert_eq!(pool.with(|| Some(3), |n| Some(*n)), Some(3));
    }
}
