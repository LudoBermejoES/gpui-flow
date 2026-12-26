mod edges;
mod general;
mod geometry;
mod handles;
mod nodes;

pub use edges::*;
pub use general::*;
pub use geometry::*;
pub use handles::*;
pub use nodes::*;

use std::sync::Arc;

/// What nodes and edges have in common.
pub trait Element {
    fn id(&self) -> &str;
    fn selected(&self) -> Option<bool>;
}

impl<T: Element> Element for Arc<T> {
    fn id(&self) -> &str {
        (**self).id()
    }

    fn selected(&self) -> Option<bool> {
        (**self).selected()
    }
}
