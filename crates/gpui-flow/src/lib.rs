//! Node based editors for gpui.
//!
//! Create a [`Flow`] entity, render it as a child and subscribe to its [`FlowEvent`]s. See
//! `examples/basic.rs`. Background, minimap and the other extras are [`LayerRenderer`]s, see
//! `examples/components.rs`.

mod a11y;
mod canvas;
mod components;
mod drag;
mod edges;
mod flow;
mod focus;
mod handle;
mod instance;
mod interaction;
mod keys;
mod nodes;
mod pan_zoom;
mod props;
mod style;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use components::*;
pub use drag::{DragContext, DragItems, EventNodes, NodeDrag, get_drag_items};
pub use edges::{
    BaseEdge, ConnectionLineProps, CustomMarker, EdgeLabelRenderer, EdgePaintProps, EdgePainter,
    EdgeProps, EdgeText, MarkerPaint, RenderEdgeLabel, get_edge_path, get_simple_bezier_path,
};
pub use flow::{Flow, SnapOptions, Target};
pub use gpui_flow_core::*;
pub use handle::{
    ConnectableHandles, HandleConnectable, HandleRef, HandleValidation, get_closest_handle,
    get_handle, handle_at, is_connection_valid, is_valid_handle,
};
pub use instance::{ElementData, NodeOrRect};
pub use nodes::{BuiltInNode, Handle, NodeProps};
pub use pan_zoom::*;
pub use props::*;
