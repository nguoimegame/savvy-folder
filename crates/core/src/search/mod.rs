//! Searches by name in a folder and all subfolders, Everything-style.

pub(crate) mod index;
mod query;
mod session;

pub use query::{Item, Query};
pub use session::{Phase, Search, SearchEvent, SearchView};
