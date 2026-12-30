use std::sync::{Mutex, MutexGuard};

/// Locks even if a thread panicked while holding it: the data here remains usable, and bringing
/// down the whole app over one failed operation is not worth it.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
