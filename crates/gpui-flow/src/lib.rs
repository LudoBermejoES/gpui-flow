//! Node based editors for gpui, a port of `@xyflow/react`.
//!
//! Create a [`ReactFlow`] entity, render it as a child and subscribe to its [`FlowEvent`]s. See
//! `examples/basic.rs`.

mod canvas;
mod components;
mod drag;
mod edges;
mod flow;
mod handle;
mod interaction;
mod nodes;
mod pan_zoom;
mod props;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

pub use components::*;
pub use drag::{DragContext, DragItems, NodeDrag, get_drag_items};
pub use edges::{BaseEdge, EdgeProps, get_edge_path, get_simple_bezier_path};
pub use flow::{ReactFlow, Target};
pub use gpui_flow_core::*;
pub use handle::{
    ConnectableHandles, HandleConnectable, HandleRef, HandleValidation, get_closest_handle,
    get_handle, handle_at, is_connection_valid, is_valid_handle,
};
pub use nodes::{Handle, NodeProps};
pub use pan_zoom::*;
pub use props::*;
