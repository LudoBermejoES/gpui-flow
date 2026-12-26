use crate::types::{
    BoundingBox, CoordinateExtent, Dimensions, InternalNodeBase, Measured, NodeBase, NodeDragItem,
    NodeLookup, NodeOrigin, Padding, PaddingWithUnit, Rect, SnapGrid, Transform, Viewport,
    XYPosition,
};

/// Position and size of [`NodeBase`], [`InternalNodeBase`] and [`NodeDragItem`].
pub trait NodeGeometry {
    fn position(&self) -> XYPosition;
    fn origin(&self) -> Option<NodeOrigin>;
    /// Measured size, or the declared one if the node is not measured yet.
    fn size(&self) -> Measured;
    /// Top left corner. Only relative to the parent for a [`NodeBase`], which doesn't know its parent.
    fn top_left(&self, node_origin: NodeOrigin) -> XYPosition;
}

fn node_size<D>(node: &NodeBase<D>, measured: Measured) -> Measured {
    Measured {
        width: measured.width.or(node.width).or(node.initial_width),
        height: measured.height.or(node.height).or(node.initial_height),
    }
}

impl<D> NodeGeometry for NodeBase<D> {
    fn position(&self) -> XYPosition {
        self.position
    }

    fn origin(&self) -> Option<NodeOrigin> {
        self.origin
    }

    fn size(&self) -> Measured {
        node_size(self, self.measured.unwrap_or_default())
    }

    fn top_left(&self, node_origin: NodeOrigin) -> XYPosition {
        get_node_position_with_origin(self, node_origin)
    }
}

impl<D> NodeGeometry for InternalNodeBase<D> {
    fn position(&self) -> XYPosition {
        self.position
    }

    fn origin(&self) -> Option<NodeOrigin> {
        self.origin
    }

    fn size(&self) -> Measured {
        node_size(self, self.measured)
    }

    fn top_left(&self, _: NodeOrigin) -> XYPosition {
        self.internals.position_absolute
    }
}

impl NodeGeometry for NodeDragItem {
    fn position(&self) -> XYPosition {
        self.position
    }

    fn origin(&self) -> Option<NodeOrigin> {
        self.origin
    }

    fn size(&self) -> Measured {
        self.measured.into()
    }

    fn top_left(&self, _: NodeOrigin) -> XYPosition {
        self.position_absolute
    }
}

pub fn get_node_dimensions(node: &impl NodeGeometry) -> Dimensions {
    let size = node.size();
    Dimensions {
        width: size.width.unwrap_or(0.0),
        height: size.height.unwrap_or(0.0),
    }
}

pub fn node_has_dimensions(node: &impl NodeGeometry) -> bool {
    let size = node.size();
    size.width.is_some() && size.height.is_some()
}

pub fn get_node_position_with_origin(
    node: &impl NodeGeometry,
    node_origin: NodeOrigin,
) -> XYPosition {
    let dimensions = get_node_dimensions(node);
    let origin = node.origin().unwrap_or(node_origin);
    let position = node.position();

    XYPosition {
        x: position.x - dimensions.width * origin[0],
        y: position.y - dimensions.height * origin[1],
    }
}

/// Unlike `f64::clamp` this doesn't panic if `min > max`, `max` wins.
pub fn clamp(val: f64, min: f64, max: f64) -> f64 {
    val.max(min).min(max)
}

/// `Math.round`: rounds half up, while `f64::round` rounds half away from zero.
pub(crate) fn js_round(value: f64) -> f64 {
    let floor = value.floor();
    if value - floor >= 0.5 {
        floor + 1.0
    } else {
        floor
    }
}

pub fn clamp_position(
    position: XYPosition,
    extent: CoordinateExtent,
    dimensions: Dimensions,
) -> XYPosition {
    XYPosition {
        x: clamp(position.x, extent[0][0], extent[1][0] - dimensions.width),
        y: clamp(position.y, extent[0][1], extent[1][1] - dimensions.height),
    }
}

pub fn clamp_position_to_parent<D>(
    child_position: XYPosition,
    child_dimensions: Dimensions,
    parent: &InternalNodeBase<D>,
) -> XYPosition {
    let parent = node_to_box(parent, [0.0, 0.0]);
    clamp_position(
        child_position,
        [[parent.x, parent.y], [parent.x2, parent.y2]],
        child_dimensions,
    )
}

/// Velocity of panning when the mouse is close to the edge of the canvas, between -1 and 1.
fn calc_auto_pan_velocity(value: f64, min: f64, max: f64) -> f64 {
    if value < min {
        clamp((value - min).abs(), 1.0, min) / min
    } else if value > max {
        -clamp((value - max).abs(), 1.0, min) / min
    } else {
        0.0
    }
}

/// How far to pan when the pointer is close to the edge of the canvas.
/// The original defaults to a `speed` of 15 and a `distance` of 40.
pub fn calc_auto_pan(pos: XYPosition, bounds: Dimensions, speed: f64, distance: f64) -> [f64; 2] {
    [
        calc_auto_pan_velocity(pos.x, distance, bounds.width - distance) * speed,
        calc_auto_pan_velocity(pos.y, distance, bounds.height - distance) * speed,
    ]
}

pub fn get_bounds_of_boxes(box1: BoundingBox, box2: BoundingBox) -> BoundingBox {
    BoundingBox {
        x: box1.x.min(box2.x),
        y: box1.y.min(box2.y),
        x2: box1.x2.max(box2.x2),
        y2: box1.y2.max(box2.y2),
    }
}

pub fn rect_to_box(rect: Rect) -> BoundingBox {
    BoundingBox {
        x: rect.x,
        y: rect.y,
        x2: rect.x + rect.width,
        y2: rect.y + rect.height,
    }
}

pub fn box_to_rect(bounds: BoundingBox) -> Rect {
    Rect {
        x: bounds.x,
        y: bounds.y,
        width: bounds.x2 - bounds.x,
        height: bounds.y2 - bounds.y,
    }
}

pub fn node_to_rect(node: &impl NodeGeometry, node_origin: NodeOrigin) -> Rect {
    let XYPosition { x, y } = node.top_left(node_origin);
    let Dimensions { width, height } = get_node_dimensions(node);
    Rect {
        x,
        y,
        width,
        height,
    }
}

pub fn node_to_box(node: &impl NodeGeometry, node_origin: NodeOrigin) -> BoundingBox {
    rect_to_box(node_to_rect(node, node_origin))
}

pub fn get_bounds_of_rects(rect1: Rect, rect2: Rect) -> Rect {
    box_to_rect(get_bounds_of_boxes(rect_to_box(rect1), rect_to_box(rect2)))
}

pub fn get_overlapping_area(a: Rect, b: Rect) -> f64 {
    let x_overlap = ((a.x + a.width).min(b.x + b.width) - a.x.max(b.x)).max(0.0);
    let y_overlap = ((a.y + a.height).min(b.y + b.height) - a.y.max(b.y)).max(0.0);

    (x_overlap * y_overlap).ceil()
}

/// Checks if an overlap covers the whole rect. A rect without an area (e.g. a hidden
/// or not yet measured node) is never fully overlapped.
pub fn is_rect_fully_overlapped(overlapping_area: f64, rect: Rect) -> bool {
    let area = rect.width * rect.height;
    area > 0.0 && overlapping_area >= area
}

pub fn snap_position(position: XYPosition, snap_grid: SnapGrid) -> XYPosition {
    XYPosition {
        x: snap_grid[0] * js_round(position.x / snap_grid[0]),
        y: snap_grid[1] * js_round(position.y / snap_grid[1]),
    }
}

/// Converts a position on the pane to flow coordinates and snaps it to `snap_grid` if there is one.
pub fn point_to_renderer_point(
    point: XYPosition,
    [tx, ty, t_scale]: Transform,
    snap_grid: Option<SnapGrid>,
) -> XYPosition {
    let position = XYPosition {
        x: (point.x - tx) / t_scale,
        y: (point.y - ty) / t_scale,
    };

    snap_grid.map_or(position, |snap_grid| snap_position(position, snap_grid))
}

/// Converts flow coordinates to a position on the pane.
pub fn renderer_point_to_point(point: XYPosition, [tx, ty, t_scale]: Transform) -> XYPosition {
    XYPosition {
        x: point.x * t_scale + tx,
        y: point.y * t_scale + ty,
    }
}

struct Paddings {
    top: f64,
    right: f64,
    bottom: f64,
    left: f64,
}

/// `viewport` is the width or height of the viewport.
fn parse_padding(padding: PaddingWithUnit, viewport: f64) -> f64 {
    match padding {
        PaddingWithUnit::Px(value) => value.floor(),
        PaddingWithUnit::Percent(value) => (viewport * value * 0.01).floor(),
    }
}

fn parse_paddings(padding: Padding, width: f64, height: f64) -> Paddings {
    let (top, right, bottom, left) = match padding {
        Padding::All(padding) => (Some(padding), Some(padding), Some(padding), Some(padding)),
        Padding::Sides(sides) => (
            sides.top.or(sides.y),
            sides.right.or(sides.x),
            sides.bottom.or(sides.y),
            sides.left.or(sides.x),
        ),
    };
    let parse = |padding: Option<PaddingWithUnit>, viewport| {
        padding.map_or(0.0, |padding| parse_padding(padding, viewport))
    };

    Paddings {
        top: parse(top, height),
        right: parse(right, width),
        bottom: parse(bottom, height),
        left: parse(left, width),
    }
}

/// The paddings that result from applying the viewport.
fn calculate_applied_paddings(
    bounds: Rect,
    viewport: Viewport,
    width: f64,
    height: f64,
) -> Paddings {
    let transform = [viewport.x, viewport.y, viewport.zoom];
    let bounds = rect_to_box(bounds);
    let top_left = renderer_point_to_point(XYPosition::new(bounds.x, bounds.y), transform);
    let bottom_right = renderer_point_to_point(XYPosition::new(bounds.x2, bounds.y2), transform);

    Paddings {
        top: top_left.y.floor(),
        right: (width - bottom_right.x).floor(),
        bottom: (height - bottom_right.y).floor(),
        left: top_left.x.floor(),
    }
}

/// Returns a viewport of the given size that encloses the bounds with padding.
pub fn get_viewport_for_bounds(
    bounds: Rect,
    width: f64,
    height: f64,
    min_zoom: f64,
    max_zoom: f64,
    padding: Padding,
) -> Viewport {
    // First we resolve all the paddings to actual pixel values
    let p = parse_paddings(padding, width, height);

    let x_zoom = (width - (p.left + p.right)) / bounds.width;
    let y_zoom = (height - (p.top + p.bottom)) / bounds.height;

    // We calculate the new x, y, zoom for a centered view
    let zoom = clamp(x_zoom.min(y_zoom), min_zoom, max_zoom);

    let bounds_center_x = bounds.x + bounds.width / 2.0;
    let bounds_center_y = bounds.y + bounds.height / 2.0;
    let x = width / 2.0 - bounds_center_x * zoom;
    let y = height / 2.0 - bounds_center_y * zoom;

    // Then we calculate the minimum padding, to respect asymmetric paddings
    let new_padding = calculate_applied_paddings(bounds, Viewport { x, y, zoom }, width, height);

    // We only want to have an offset if the new padding is smaller than the required padding
    let offset_left = (new_padding.left - p.left).min(0.0);
    let offset_top = (new_padding.top - p.top).min(0.0);
    let offset_right = (new_padding.right - p.right).min(0.0);
    let offset_bottom = (new_padding.bottom - p.bottom).min(0.0);

    Viewport {
        x: x - offset_left + offset_right,
        y: y - offset_top + offset_bottom,
        zoom,
    }
}

/// Converts the position of a child to an absolute position.
pub fn evaluate_absolute_position<D>(
    position: XYPosition,
    dimensions: Dimensions,
    parent_id: &str,
    node_lookup: &NodeLookup<D>,
    node_origin: NodeOrigin,
) -> XYPosition {
    let Some(parent) = node_lookup.get(parent_id) else {
        return position;
    };

    let origin = parent.origin.unwrap_or(node_origin);
    let parent_position = parent.internals.position_absolute;
    XYPosition {
        x: position.x + (parent_position.x - dimensions.width * origin[0]),
        y: position.y + (parent_position.y - dimensions.height * origin[1]),
    }
}
