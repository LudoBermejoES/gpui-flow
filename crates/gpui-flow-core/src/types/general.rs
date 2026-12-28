use std::sync::Arc;

use indexmap::IndexMap;

use super::{EdgeBase, HandleBounds, InternalNodeBase, NodeBase, Position, XYPosition};

/// The minimal description of an edge between two nodes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct Connection {
    pub source: String,
    pub target: String,
    pub source_handle: Option<String>,
    pub target_handle: Option<String>,
}

/// A [`Connection`] that includes the id of its edge.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct NodeConnection {
    pub edge_id: String,
    pub source: String,
    pub target: String,
    pub source_handle: Option<String>,
    pub target_handle: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum ConnectionMode {
    /// Only allows source to target edges.
    #[default]
    Strict,
    /// Allows source to source and target to target edges as well.
    Loose,
}

/// Tells where in the flow the user currently is and how zoomed in or out it is.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Viewport {
    pub x: f64,
    pub y: f64,
    pub zoom: f64,
}

impl Default for Viewport {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(try_from = "PaddingJson", into = "PaddingJson")
)]
pub enum PaddingWithUnit {
    Px(f64),
    Percent(f64),
}

/// `number | "10px" | "10%"`
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum PaddingJson {
    Px(f64),
    Text(String),
}

#[cfg(feature = "serde")]
impl TryFrom<PaddingJson> for PaddingWithUnit {
    type Error = String;

    fn try_from(json: PaddingJson) -> Result<Self, String> {
        let text = match json {
            PaddingJson::Px(value) => return Ok(Self::Px(value)),
            PaddingJson::Text(text) => text,
        };
        let (number, unit): (_, fn(f64) -> Self) = match text.strip_suffix('%') {
            Some(number) => (number, Self::Percent),
            None => (text.strip_suffix("px").unwrap_or(""), Self::Px),
        };
        match number.trim().parse() {
            Ok(number) => Ok(unit(number)),
            Err(_) => Err(format!("the padding {text:?} is not a number, px or %")),
        }
    }
}

#[cfg(feature = "serde")]
impl From<PaddingWithUnit> for PaddingJson {
    fn from(padding: PaddingWithUnit) -> Self {
        match padding {
            PaddingWithUnit::Px(value) => Self::Px(value),
            PaddingWithUnit::Percent(value) => Self::Text(format!("{value}%")),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum Padding {
    All(PaddingWithUnit),
    /// `top`, `right`, `bottom` and `left` win over `x` and `y`.
    Sides(PaddingSides),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(default)
)]
pub struct PaddingSides {
    pub top: Option<PaddingWithUnit>,
    pub right: Option<PaddingWithUnit>,
    pub bottom: Option<PaddingWithUnit>,
    pub left: Option<PaddingWithUnit>,
    pub x: Option<PaddingWithUnit>,
    pub y: Option<PaddingWithUnit>,
}

/// Options of `fitView` that decide on the resulting viewport.
/// The animation options are up to the caller that applies the viewport.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FitViewOptionsBase {
    pub padding: Option<Padding>,
    pub include_hidden_nodes: bool,
    pub min_zoom: Option<f64>,
    pub max_zoom: Option<f64>,
    /// Ids of the nodes to fit. `None` fits all nodes.
    pub nodes: Option<Vec<String>>,
}

pub type SnapGrid = [f64; 2];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum PanOnScrollMode {
    #[default]
    Free,
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "kebab-case")
)]
pub enum PanelPosition {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
    CenterLeft,
    CenterRight,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum SelectionMode {
    Partial,
    #[default]
    Full,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SelectionRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub start_x: f64,
    pub start_y: f64,
}

/// Called with the id and the message of an error.
pub type OnError<'a> = &'a dyn Fn(&str, &str);

#[derive(Clone, Debug)]
pub struct ConnectionInProgress<D = ()> {
    /// `Some` if the connection is above a handle or inside the connection radius.
    pub is_valid: Option<bool>,
    /// Start position in flow coordinates.
    pub from: XYPosition,
    pub from_handle: HandleBounds,
    pub from_position: Position,
    pub from_node: InternalNodeBase<D>,
    /// End position in flow coordinates.
    pub to: XYPosition,
    pub to_handle: Option<HandleBounds>,
    pub to_position: Position,
    pub to_node: Option<InternalNodeBase<D>>,
    /// Pointer position relative to the pane, in screen coordinates.
    pub pointer: XYPosition,
}

#[derive(Clone, Debug, Default)]
#[expect(
    clippy::large_enum_variant,
    reason = "a flow only has one connection state"
)]
pub enum ConnectionState<D = ()> {
    #[default]
    NoConnection,
    InProgress(ConnectionInProgress<D>),
}

/// Connections by edge endpoints. Holders of the `Arc` keep an unchanged snapshot.
pub type ConnectionMap = Arc<IndexMap<String, NodeConnection>>;

/// Connections by `nodeId`, `nodeId-type` and `nodeId-type-handleId`.
pub type ConnectionLookup = IndexMap<String, ConnectionMap>;

/// Nodes and edges that are about to be deleted.
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteElements<N = (), E = ()> {
    pub nodes: Vec<Arc<NodeBase<N>>>,
    pub edges: Vec<Arc<EdgeBase<E>>>,
}

/// How z-indexing is calculated for nodes and edges.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum ZIndexMode {
    /// Manages z-indexing for selections and sub flows.
    Auto,
    /// Only manages z-indexing for selections.
    #[default]
    Basic,
    /// Does not apply any automatic z-indexing.
    Manual,
}
