use std::sync::Arc;

use indexmap::IndexMap;

#[cfg(feature = "serde")]
use super::ExtraFields;
use super::{Connection, Element, HandleType, Position};

/// The edge data structure provided by the user. `D` is the custom data of the edge.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(remote = "Self", rename_all = "camelCase")
)]
pub struct EdgeBase<D = ()> {
    /// What the JSON of a saved edge has beyond these fields, like `style` and `className`, which
    /// the flow does not apply.
    // first, so that a field that is set wins over a `null` that was read
    #[cfg(feature = "serde")]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub extra: ExtraFields,
    /// Unique id of an edge.
    pub id: String,
    /// Type of edge defined in the edge types.
    pub r#type: Option<String>,
    /// Id of the source node.
    pub source: String,
    /// Id of the target node.
    pub target: String,
    /// Id of the source handle, only needed if there are multiple handles per node.
    pub source_handle: Option<String>,
    /// Id of the target handle, only needed if there are multiple handles per node.
    pub target_handle: Option<String>,
    pub animated: Option<bool>,
    pub hidden: Option<bool>,
    pub deletable: Option<bool>,
    pub selectable: Option<bool>,
    /// Whether Tab reaches the edge, wins over the prop of the flow.
    pub focusable: Option<bool>,
    /// Arbitrary data passed to an edge. An edge saved without it stays without it if `D` writes
    /// `null` then, as `()`, `Option` and `serde_json::Value` do. A struct reads none and `null`
    /// as its default and writes that: use `Option<D>` to tell them apart.
    #[cfg_attr(feature = "serde", serde(default))]
    pub data: D,
    pub selected: Option<bool>,
    pub marker_start: Option<EdgeMarkerType>,
    pub marker_end: Option<EdgeMarkerType>,
    pub z_index: Option<i64>,
    /// Shape of the path of a built-in edge.
    pub path_options: Option<PathOptions>,
    /// The name for screen readers. `None` or `""` gives "Edge from a to b", `Some(None)`
    /// (`null` in React Flow) no name.
    #[cfg_attr(
        feature = "serde",
        serde(default, with = "serde_with::rust::double_option")
    )]
    pub aria_label: Option<Option<String>>,
    /// Role for screen readers, a name of ARIA like `"button"`.
    /// An unknown name counts as not set, and so do `none` and `presentation`.
    pub aria_role: Option<String>,
    /// Width of the invisible area around the edge that makes it easier to click.
    pub interaction_width: Option<f64>,
    /// Text at the center of the edge.
    pub label: Option<String>,
    /// Defaults to `true`.
    pub label_show_bg: Option<bool>,
    /// Horizontal and vertical padding, defaults to `[2, 4]`.
    pub label_bg_padding: Option<[f64; 2]>,
    /// Defaults to 2.
    pub label_bg_border_radius: Option<f64>,
    /// Which ends can be dragged to another handle. `None` follows `edges_reconnectable` of the
    /// flow.
    pub reconnectable: Option<Reconnectable>,
    /// Look of the line.
    #[cfg(feature = "gpui")]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub style: Option<super::EdgeStyle>,
    /// Look of the label's text. Lengths are in flow units, like in `label_bg_style`.
    #[cfg(feature = "gpui")]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub label_style: Option<gpui::StyleRefinement>,
    #[cfg(feature = "gpui")]
    #[cfg_attr(feature = "serde", serde(skip))]
    pub label_bg_style: Option<gpui::StyleRefinement>,
}

/// `pathOptions`. A built-in type reads what its path takes: `default` the curvature,
/// `smoothstep` everything else, `step` the offset. `None` is the default of the path function.
/// What a saved `pathOptions` has beyond these numbers, as that of a custom edge can, is in
/// `extra["pathOptions"]` of the edge.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct PathOptions {
    pub curvature: Option<f64>,
    pub offset: Option<f64>,
    pub border_radius: Option<f64>,
    pub step_position: Option<f64>,
}

/// Which ends of an edge can be dragged to another handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(from = "ReconnectableJson", into = "ReconnectableJson")
)]
pub enum Reconnectable {
    /// `true`
    Both,
    /// `false`
    Neither,
    /// Only the source or the target end.
    Only(HandleType),
}

/// `boolean | HandleType`
#[cfg(feature = "serde")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum ReconnectableJson {
    Ends(bool),
    Only(HandleType),
}

#[cfg(feature = "serde")]
impl From<ReconnectableJson> for Reconnectable {
    fn from(json: ReconnectableJson) -> Self {
        match json {
            ReconnectableJson::Ends(true) => Self::Both,
            ReconnectableJson::Ends(false) => Self::Neither,
            ReconnectableJson::Only(end) => Self::Only(end),
        }
    }
}

#[cfg(feature = "serde")]
impl From<Reconnectable> for ReconnectableJson {
    fn from(reconnectable: Reconnectable) -> Self {
        match reconnectable {
            Reconnectable::Both => Self::Ends(true),
            Reconnectable::Neither => Self::Ends(false),
            Reconnectable::Only(end) => Self::Only(end),
        }
    }
}

impl<D: Default> EdgeBase<D> {
    pub fn new(
        id: impl Into<String>,
        source: impl Into<String>,
        target: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            source: source.into(),
            target: target.into(),
            ..Default::default()
        }
    }
}

/// Options for edges that do not set them, see [`EdgeBase`] for their meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct DefaultEdgeOptions<D = ()> {
    pub r#type: Option<String>,
    pub animated: Option<bool>,
    pub hidden: Option<bool>,
    pub deletable: Option<bool>,
    pub selectable: Option<bool>,
    pub focusable: Option<bool>,
    /// Only used for new edges, an existing edge always has data.
    pub data: Option<D>,
    pub marker_start: Option<EdgeMarkerType>,
    pub marker_end: Option<EdgeMarkerType>,
    pub z_index: Option<i64>,
    pub path_options: Option<PathOptions>,
    pub aria_label: Option<Option<String>>,
    pub aria_role: Option<String>,
    pub interaction_width: Option<f64>,
    pub label: Option<String>,
    pub label_show_bg: Option<bool>,
    pub label_bg_padding: Option<[f64; 2]>,
    pub label_bg_border_radius: Option<f64>,
    pub reconnectable: Option<Reconnectable>,
    /// Look of the line.
    #[cfg(feature = "gpui")]
    pub style: Option<super::EdgeStyle>,
    /// Look of the label's text. Lengths are in flow units, like in `label_bg_style`.
    #[cfg(feature = "gpui")]
    pub label_style: Option<gpui::StyleRefinement>,
    #[cfg(feature = "gpui")]
    pub label_bg_style: Option<gpui::StyleRefinement>,
}

// derived, this would need `D: Default`
impl<D> Default for DefaultEdgeOptions<D> {
    fn default() -> Self {
        Self {
            r#type: None,
            animated: None,
            hidden: None,
            deletable: None,
            selectable: None,
            focusable: None,
            data: None,
            marker_start: None,
            marker_end: None,
            z_index: None,
            path_options: None,
            aria_label: None,
            aria_role: None,
            interaction_width: None,
            label: None,
            label_show_bg: None,
            label_bg_padding: None,
            label_bg_border_radius: None,
            reconnectable: None,
            #[cfg(feature = "gpui")]
            style: None,
            #[cfg(feature = "gpui")]
            label_style: None,
            #[cfg(feature = "gpui")]
            label_bg_style: None,
        }
    }
}

impl<D: Clone> DefaultEdgeOptions<D> {
    /// `{ ...defaultEdgeOptions, ...edge }`
    pub fn apply_to(&self, edge: &EdgeBase<D>) -> EdgeBase<D> {
        let edge = edge.clone();
        EdgeBase {
            r#type: edge.r#type.or_else(|| self.r#type.clone()),
            animated: edge.animated.or(self.animated),
            hidden: edge.hidden.or(self.hidden),
            deletable: edge.deletable.or(self.deletable),
            selectable: edge.selectable.or(self.selectable),
            focusable: edge.focusable.or(self.focusable),
            marker_start: edge.marker_start.or_else(|| self.marker_start.clone()),
            marker_end: edge.marker_end.or_else(|| self.marker_end.clone()),
            z_index: edge.z_index.or(self.z_index),
            path_options: edge.path_options.or(self.path_options),
            aria_label: edge.aria_label.or_else(|| self.aria_label.clone()),
            aria_role: edge.aria_role.or_else(|| self.aria_role.clone()),
            interaction_width: edge.interaction_width.or(self.interaction_width),
            label: edge.label.or_else(|| self.label.clone()),
            label_show_bg: edge.label_show_bg.or(self.label_show_bg),
            label_bg_padding: edge.label_bg_padding.or(self.label_bg_padding),
            label_bg_border_radius: edge.label_bg_border_radius.or(self.label_bg_border_radius),
            reconnectable: edge.reconnectable.or(self.reconnectable),
            #[cfg(feature = "gpui")]
            style: edge.style.or_else(|| self.style.clone()),
            #[cfg(feature = "gpui")]
            label_style: edge.label_style.or_else(|| self.label_style.clone()),
            #[cfg(feature = "gpui")]
            label_bg_style: edge.label_bg_style.or_else(|| self.label_bg_style.clone()),
            ..edge
        }
    }

    /// `{ ...defaultEdgeOptions, ...connection }`: the edge for a new connection. A controlled
    /// flow can pass it to [`add_edge`](crate::add_edge).
    pub fn new_edge(&self, connection: Connection) -> EdgeBase<D>
    where
        D: Default,
    {
        self.apply_to(&EdgeBase {
            id: crate::get_edge_id(&connection),
            source: connection.source,
            target: connection.target,
            source_handle: connection.source_handle,
            target_handle: connection.target_handle,
            data: self.data.clone().unwrap_or_default(),
            ..Default::default()
        })
    }
}

impl<D> Element for EdgeBase<D> {
    fn id(&self) -> &str {
        &self.id
    }

    fn selected(&self) -> Option<bool> {
        self.selected
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum ConnectionLineType {
    /// The type `"default"`.
    #[default]
    #[cfg_attr(feature = "serde", serde(rename = "default"))]
    Bezier,
    Straight,
    Step,
    SmoothStep,
    SimpleBezier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum MarkerType {
    Arrow,
    ArrowClosed,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    serde_with::skip_serializing_none,
    derive(serde::Serialize, serde::Deserialize),
    serde(remote = "Self", rename_all = "camelCase")
)]
pub struct EdgeMarker {
    /// What the JSON of a saved marker has beyond these fields, or as `null`.
    #[cfg(feature = "serde")]
    #[cfg_attr(feature = "serde", serde(flatten))]
    pub extra: ExtraFields,
    pub r#type: MarkerType,
    pub color: Option<String>,
    /// Defaults to 12.5, like the height.
    pub width: Option<f64>,
    pub height: Option<f64>,
    /// `strokeWidth` (the default) multiplies the size with the width of the edge,
    /// `userSpaceOnUse` does not.
    pub marker_units: Option<String>,
    /// `auto-start-reverse` (the default), `auto` or an angle in degrees.
    pub orient: Option<String>,
    pub stroke_width: Option<f64>,
}

impl EdgeMarker {
    pub fn new(r#type: MarkerType) -> Self {
        Self {
            r#type,
            color: None,
            width: None,
            height: None,
            marker_units: None,
            orient: None,
            stroke_width: None,
            #[cfg(feature = "serde")]
            extra: ExtraFields::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(untagged)
)]
pub enum EdgeMarkerType {
    /// Id of a custom marker.
    Custom(String),
    Marker(EdgeMarker),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EdgePosition {
    pub source_x: f64,
    pub source_y: f64,
    pub target_x: f64,
    pub target_y: f64,
    pub source_position: Position,
    pub target_position: Position,
}

pub type EdgeLookup<D = ()> = IndexMap<String, Arc<EdgeBase<D>>>;
