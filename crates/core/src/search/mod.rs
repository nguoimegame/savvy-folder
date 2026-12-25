//! Tìm theo tên trong một thư mục và mọi cấp bên dưới, theo cách của Everything.

pub(crate) mod index;
mod query;
mod session;

pub use query::{Item, Query};
pub use session::{Phase, Search, SearchEvent, SearchView};
