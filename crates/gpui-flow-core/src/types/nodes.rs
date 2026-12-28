use std::{ops::Deref, sync::Arc};

use indexmap::{IndexMap, IndexSet};

#[cfg(feature = "serde")]
use super::{ExtraFields, read_extent};

use super::{
    CoordinateExtent, Dimensions, Element, HandleBounds, HandleType, Position, XYPosition,
};

/// The node data structure provided by the user. `D` is the custom data of the node.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(remote = "Self", rename_all = "camelCase")
)]
pub struct NodeBase<D = ()> {
    /// What the JSON of a saved node has beyond these fields, like `style` and `className`, which
    /// the flow does not apply. `extra["position"]` and `extra["measured"]` hold what those two had
    /// beyond their numbers.
    // first, so that a field that is set wins over a `null` that was read
    #[cfg(feature = "serde")]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub extra: ExtraFields,
    /// Unique id of a node.
    pub id: String,
    /// Position of a node on the pane, relative to its parent if it has one.
    pub position: XYPosition,
    /// Arbitrary data passed to a node. A saved node without it reads it as `null`, which only
    /// `()`, `Option` and `serde_json::Value` take: use `Option<D>` for a struct. Data that writes
    /// `null` is left out.
    pub data: D,
    /// Type of node defined in the node types.
    pub r#type: Option<String>,
    /// Only relevant for the default, source and target node types.
    pub source_position: Option<Position>,
    /// Only relevant for the default, source and target node types.
    pub target_position: Option<Position>,
    pub hidden: Option<bool>,
    pub selected: Option<bool>,
    /// Whether or not the node is currently being dragged.
    pub dragging: Option<bool>,
    pub draggable: Option<bool>,
    pub selectable: Option<bool>,
    /// Whether Tab reaches the node, wins over the prop of the flow.
    pub focusable: Option<bool>,
    pub connectable: Option<bool>,
    pub deletable: Option<bool>,
    /// Name of the elements inside the node that act as drag handles.
    pub drag_handle: Option<String>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub initial_width: Option<f64>,
    pub initial_height: Option<f64>,
    /// Parent node id, used for creating sub flows.
    pub parent_id: Option<String>,
    pub z_index: Option<i64>,
    /// Boundary a node can be moved in.
    pub extent: Option<NodeExtent>,
    /// Expand the parent when this node is dragged to the edge of the parent's bounds.
    pub expand_parent: Option<bool>,
    /// The name for screen readers.
    pub aria_label: Option<String>,
    /// Role for screen readers, a name of ARIA like `"button"`.
    /// An unknown name counts as not set, and so do `none` and `presentation`.
    pub aria_role: Option<String>,
    /// Origin of the node relative to its position.
    pub origin: Option<NodeOrigin>,
    pub handles: Option<Vec<NodeHandle>>,
    pub measured: Option<Measured>,
    pub resizing: Option<bool>,
    /// Look of this node, wins over the defaults of its type. Lengths are in flow units, they scale
    /// with the zoom. The methods of [`gpui::Styled`] set it: `Node::new(..).bg(color).rounded_lg()`.
    #[cfg(feature = "gpui")]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub style: gpui::StyleRefinement,
}

#[cfg(feature = "gpui")]
impl<D> gpui::Styled for NodeBase<D> {
    fn style(&mut self) -> &mut gpui::StyleRefinement {
        &mut self.style
    }
}

impl<D> NodeBase<D> {
    pub fn new(id: impl Into<String>, position: XYPosition, data: D) -> Self {
        Self {
            id: id.into(),
            position,
            data,
            r#type: None,
            source_position: None,
            target_position: None,
            hidden: None,
            selected: None,
            dragging: None,
            draggable: None,
            selectable: None,
            focusable: None,
            connectable: None,
            deletable: None,
            drag_handle: None,
            width: None,
            height: None,
            initial_width: None,
            initial_height: None,
            parent_id: None,
            z_index: None,
            extent: None,
            expand_parent: None,
            aria_label: None,
            aria_role: None,
            origin: None,
            handles: None,
            measured: None,
            resizing: None,
            #[cfg(feature = "serde")]
            extra: ExtraFields::new(),
            #[cfg(feature = "gpui")]
            style: gpui::StyleRefinement::default(),
        }
    }
}

impl<D> Element for NodeBase<D> {
    fn id(&self) -> &str {
        &self.id
    }

    fn selected(&self) -> Option<bool> {
        self.selected
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum NodeExtent {
    Parent,
    #[cfg_attr(feature = "serde", serde(untagged))]
    Coordinate(
        #[cfg_attr(feature = "serde", serde(deserialize_with = "read_extent"))] CoordinateExtent,
    ),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize)
)]
pub struct Measured {
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl From<Dimensions> for Measured {
    fn from(dimensions: Dimensions) -> Self {
        Self {
            width: Some(dimensions.width),
            height: Some(dimensions.height),
        }
    }
}

/// A user node with the state the library keeps for it.
/// Fields of the user node are available through `Deref`; `measured` is the internal one.
#[derive(Debug)]
pub struct InternalNodeBase<D = ()> {
    pub measured: Measured,
    pub internals: NodeInternals<D>,
}

#[derive(Debug)]
pub struct NodeInternals<D = ()> {
    pub position_absolute: XYPosition,
    pub z: i64,
    pub root_parent_index: Option<i64>,
    /// The node object provided by the user.
    pub user_node: Arc<NodeBase<D>>,
    pub handle_bounds: Option<NodeHandleBounds>,
    pub is_parent: bool,
}

impl<D> Deref for InternalNodeBase<D> {
    type Target = NodeBase<D>;

    fn deref(&self) -> &NodeBase<D> {
        &self.internals.user_node
    }
}

// not derived, because that would require `D: Clone`
impl<D> Clone for InternalNodeBase<D> {
    fn clone(&self) -> Self {
        Self {
            measured: self.measured,
            internals: self.internals.clone(),
        }
    }
}

impl<D> Clone for NodeInternals<D> {
    fn clone(&self) -> Self {
        Self {
            position_absolute: self.position_absolute,
            z: self.z,
            root_parent_index: self.root_parent_index,
            user_node: self.user_node.clone(),
            handle_bounds: self.handle_bounds.clone(),
            is_parent: self.is_parent,
        }
    }
}

impl<D> Element for InternalNodeBase<D> {
    fn id(&self) -> &str {
        &self.id
    }

    fn selected(&self) -> Option<bool> {
        self.selected
    }
}

/// Measured handle bounds of a node, grouped by handle type.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct NodeHandleBounds {
    pub source: Vec<HandleBounds>,
    pub target: Vec<HandleBounds>,
}

/// A measurement of a rendered node.
#[derive(Clone, Debug, PartialEq)]
pub struct InternalNodeUpdate {
    pub id: String,
    /// Size of the node in flow coordinates, i.e. without zoom.
    pub dimensions: Dimensions,
    /// Handles relative to the node in flow coordinates, i.e. without zoom.
    pub handle_bounds: NodeHandleBounds,
    pub force: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NodeDragItem {
    pub id: String,
    pub position: XYPosition,
    /// Distance from the mouse cursor to the node when dragging started.
    pub distance: XYPosition,
    pub measured: Dimensions,
    pub position_absolute: XYPosition,
    pub extent: Option<NodeExtent>,
    pub parent_id: Option<String>,
    pub origin: Option<NodeOrigin>,
    pub expand_parent: Option<bool>,
    pub dragging: Option<bool>,
}

/// `[0, 0]` places a node at the top left corner of its position, `[0.5, 0.5]` right in the center
/// and `[1, 1]` at the bottom right.
pub type NodeOrigin = [f64; 2];

/// Handle layout declared by the user on [`NodeBase::handles`].
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(remote = "Self")
)]
pub struct NodeHandle {
    /// What the JSON of a saved handle has beyond these fields, or as `null`.
    #[cfg(feature = "serde")]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub extra: ExtraFields,
    pub id: Option<String>,
    pub x: f64,
    pub y: f64,
    pub position: Position,
    pub r#type: HandleType,
    pub width: Option<f64>,
    pub height: Option<f64>,
}

impl NodeHandle {
    /// A handle at `at` relative to its node. A literal would not compile both with and without
    /// the `serde` feature.
    pub fn new(r#type: HandleType, position: Position, at: XYPosition) -> Self {
        Self {
            id: None,
            x: at.x,
            y: at.y,
            position,
            r#type,
            width: None,
            height: None,
            #[cfg(feature = "serde")]
            extra: ExtraFields::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum Align {
    #[default]
    Center,
    Start,
    End,
}

pub type NodeLookup<D = ()> = IndexMap<String, InternalNodeBase<D>>;

/// Ids of the children of every parent node.
pub type ParentLookup = IndexMap<String, IndexSet<String>>;
