//! UI independent core of gpui-flow: types, changesets, graph helpers, edge paths and
//! sub flows.
//!
//! - Nodes and edges are immutable `Arc`s. `Arc::ptr_eq` tells which ones to skip because
//!   they did not change.
//! - `update` and `data` changes are a [`Patch`].
//! - Lookups are insertion ordered. [`ParentLookup`] holds child ids, not nodes.
//! - Functions do not call back into the view, they return a value for the caller to act on.
//! - The `style` fields of nodes and edges need the types of gpui, so they are behind the `gpui`
//!   feature, which the `gpui-flow` crate turns on.

mod changes;
mod drag;
mod minimap;
mod resizer;
mod types;
mod utils;

pub use changes::*;
pub use drag::*;
pub use minimap::*;
pub use resizer::*;
pub use types::*;
pub use utils::*;
