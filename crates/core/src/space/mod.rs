//! Space map: filter, size tree, scanning, treemap layout, and change watching.

pub mod filter;
mod layout;
pub(crate) mod scan;
pub(crate) mod tree;
mod watch;

pub use filter::Filter;
pub use layout::{Tile, TileKind, TileMap, TileRequest};
pub use scan::{Space, SpaceEvent};
pub use tree::{ExtTotal, SpaceRow};
