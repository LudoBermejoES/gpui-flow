//! UI independent core of gpui-flow, ported from `@xyflow/system` 1.0.2
//! (<https://github.com/xyflow/xyflow>, MIT, Copyright (c) 2019-2025 webkid GmbH).
//!
//! Names follow the original in Rust casing. Where the languages differ:
//!
//! - Nodes and edges are immutable `Arc`s. `Arc::ptr_eq` replaces the `===` checks the original
//!   uses to skip unchanged elements.
//! - `Partial<T>` (`update` and `data` changes) is a [`Patch`].
//! - Lookups are insertion ordered like JS `Map`s. [`ParentLookup`] holds child ids, not nodes.
//! - Functions that awaited a callback or a DOM transition return a value for the caller to act on.
//! - The `style` fields of nodes and edges need the types of gpui, so they are behind the `gpui`
//!   feature, which the `gpui-flow` crate turns on.

mod changes;
mod minimap;
mod resizer;
mod types;
mod utils;

pub use changes::*;
pub use minimap::*;
pub use resizer::*;
pub use types::*;
pub use utils::*;
