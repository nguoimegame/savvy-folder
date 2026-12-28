use std::sync::{Mutex, MutexGuard};

/// Khóa, kể cả khi một luồng đã hỏng lúc đang giữ: dữ liệu ở đây luôn dùng tiếp được, còn dừng
/// cả app vì một việc hỏng thì không đáng.
pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}
