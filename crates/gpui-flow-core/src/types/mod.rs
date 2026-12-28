mod edges;
mod general;
mod geometry;
mod handles;
#[cfg(feature = "serde")]
mod json;
mod nodes;
#[cfg(feature = "gpui")]
mod style;

pub use edges::*;
pub use general::*;
pub use geometry::*;
pub use handles::*;
#[cfg(feature = "serde")]
pub use json::ExtraFields;
#[cfg(feature = "serde")]
use json::read_extent;
pub use nodes::*;
#[cfg(feature = "gpui")]
pub use style::*;

use std::sync::Arc;

/// `ReactFlowJsonObject`, what `toObject` gives. With the `serde` feature its JSON is that of
/// xyflow. Unknown keys of `position`, `measured` and `viewport`, which xyflow does not type as
/// open, are dropped.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct FlowJsonObject<N = (), E = ()> {
    #[cfg_attr(
        feature = "serde",
        serde(bound(
            serialize = "N: serde::Serialize",
            deserialize = "N: serde::Deserialize<'de>"
        ))
    )]
    pub nodes: Vec<Arc<NodeBase<N>>>,
    #[cfg_attr(
        feature = "serde",
        serde(bound(
            serialize = "E: serde::Serialize",
            deserialize = "E: serde::Deserialize<'de> + Default"
        ))
    )]
    pub edges: Vec<Arc<EdgeBase<E>>>,
    #[cfg_attr(feature = "serde", serde(serialize_with = "json::as_javascript"))]
    pub viewport: Viewport,
}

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
