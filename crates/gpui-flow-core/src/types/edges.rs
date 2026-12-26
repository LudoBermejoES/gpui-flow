use std::sync::Arc;

use indexmap::IndexMap;

use super::{Element, Position};

/// The edge data structure provided by the user. `D` is the custom data of the edge.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgeBase<D = ()> {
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
    /// Arbitrary data passed to an edge.
    pub data: D,
    pub selected: Option<bool>,
    pub marker_start: Option<EdgeMarkerType>,
    pub marker_end: Option<EdgeMarkerType>,
    pub z_index: Option<i64>,
    pub aria_label: Option<String>,
    /// Width of the invisible area around the edge that makes it easier to click.
    pub interaction_width: Option<f64>,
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

impl<D> Element for EdgeBase<D> {
    fn id(&self) -> &str {
        &self.id
    }

    fn selected(&self) -> Option<bool> {
        self.selected
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionLineType {
    /// `"default"` in the original.
    #[default]
    Bezier,
    Straight,
    Step,
    SmoothStep,
    SimpleBezier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerType {
    Arrow,
    ArrowClosed,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EdgeMarker {
    pub r#type: MarkerType,
    pub color: Option<String>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub marker_units: Option<String>,
    pub orient: Option<String>,
    pub stroke_width: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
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
