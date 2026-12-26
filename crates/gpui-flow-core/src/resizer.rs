//! Port of `packages/system/src/xyresizer`.

use crate::{
    changes::{DimensionChange, NodeChange, SetAttributes, position_change},
    types::{
        CoordinateExtent, Dimensions, NodeExtent, NodeLookup, NodeOrigin, ParentLookup, Rect,
        XYPosition,
    },
    utils::{ParentExpandChild, evaluate_absolute_position, handle_expand_parent},
};

/// Where a resize control sits on the node.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ControlPosition {
    Top,
    Right,
    Bottom,
    Left,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ResizeControlVariant {
    Line,
    #[default]
    Handle,
}

/// Restricts a control to one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeControlDirection {
    Horizontal,
    Vertical,
}

pub const XY_RESIZER_HANDLE_POSITIONS: [ControlPosition; 4] = [
    ControlPosition::TopLeft,
    ControlPosition::TopRight,
    ControlPosition::BottomLeft,
    ControlPosition::BottomRight,
];

pub const XY_RESIZER_LINE_POSITIONS: [ControlPosition; 4] = [
    ControlPosition::Top,
    ControlPosition::Right,
    ControlPosition::Bottom,
    ControlPosition::Left,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlDirection {
    pub is_horizontal: bool,
    pub is_vertical: bool,
    pub affects_x: bool,
    pub affects_y: bool,
}

pub fn get_control_direction(position: ControlPosition) -> ControlDirection {
    use ControlPosition::*;
    let affects_x = matches!(position, Left | TopLeft | BottomLeft);
    let affects_y = matches!(position, Top | TopLeft | TopRight);
    ControlDirection {
        is_horizontal: affects_x || matches!(position, Right | TopRight | BottomRight),
        is_vertical: affects_y || matches!(position, Bottom | BottomLeft | BottomRight),
        affects_x,
        affects_y,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ResizeParams {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// Direction of a resize per axis: 0 = no change, 1 = increase, -1 = decrease,
/// inverted on an axis whose control moves the node's origin.
pub fn get_resize_direction(
    prev: ResizeParams,
    next: ResizeParams,
    control: ControlDirection,
) -> [i8; 2] {
    let axis = |delta: f64, inverted: bool| {
        let sign = (delta > 0.0) as i8 - (delta < 0.0) as i8;
        if inverted { -sign } else { sign }
    };
    [
        axis(next.width - prev.width, control.affects_x),
        axis(next.height - prev.height, control.affects_y),
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizeBoundaries {
    pub min_width: f64,
    pub min_height: f64,
    pub max_width: f64,
    pub max_height: f64,
}

impl Default for ResizeBoundaries {
    fn default() -> Self {
        Self {
            min_width: 10.0,
            min_height: 10.0,
            max_width: f64::MAX,
            max_height: f64::MAX,
        }
    }
}

/// Node geometry and pointer position at the start of a resize.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizeStart {
    pub params: ResizeParams,
    pub pointer: XYPosition,
    pub aspect_ratio: f64,
}

fn lower_clamp(value: f64, bound: f64) -> f64 {
    (bound - value).max(0.0)
}

fn upper_clamp(value: f64, bound: f64) -> f64 {
    (value - bound).max(0.0)
}

fn size_clamp(size: f64, min: f64, max: f64) -> f64 {
    (min - size).max(size - max).max(0.0)
}

/// Node geometry after moving a resize control to `pointer` (already snapped).
///
/// Every restriction (min/max size, `extent` from the parent, `child_extent` from
/// the children, and each of those seen through the aspect ratio) yields how much
/// it cuts from the pointer distance. The strongest cut per axis is applied.
#[allow(clippy::too_many_arguments)]
pub fn get_dimensions_after_resize(
    start: ResizeStart,
    control: ControlDirection,
    pointer: XYPosition,
    boundaries: ResizeBoundaries,
    keep_aspect_ratio: bool,
    node_origin: NodeOrigin,
    extent: Option<CoordinateExtent>,
    child_extent: Option<CoordinateExtent>,
) -> ResizeParams {
    let ControlDirection {
        is_horizontal,
        is_vertical,
        mut affects_x,
        mut affects_y,
    } = control;
    let is_diagonal = is_horizontal && is_vertical;
    let ResizeBoundaries {
        min_width,
        min_height,
        max_width,
        max_height,
    } = boundaries;
    let ResizeParams {
        x: start_x,
        y: start_y,
        width: start_width,
        height: start_height,
    } = start.params;
    let ratio = start.aspect_ratio;

    let mut dist_x = if is_horizontal {
        (pointer.x - start.pointer.x).floor()
    } else {
        0.0
    };
    let mut dist_y = if is_vertical {
        (pointer.y - start.pointer.y).floor()
    } else {
        0.0
    };

    let new_width = start_width + if affects_x { -dist_x } else { dist_x };
    let new_height = start_height + if affects_y { -dist_y } else { dist_y };

    let origin_x = -node_origin[0] * start_width;
    let origin_y = -node_origin[1] * start_height;

    let mut clamp_x = size_clamp(new_width, min_width, max_width);
    let mut clamp_y = size_clamp(new_height, min_height, max_height);

    if let Some([min, max]) = extent {
        if affects_x && dist_x < 0.0 {
            clamp_x = clamp_x.max(lower_clamp(start_x + dist_x + origin_x, min[0]));
        } else if !affects_x && dist_x > 0.0 {
            clamp_x = clamp_x.max(upper_clamp(start_x + new_width + origin_x, max[0]));
        }
        if affects_y && dist_y < 0.0 {
            clamp_y = clamp_y.max(lower_clamp(start_y + dist_y + origin_y, min[1]));
        } else if !affects_y && dist_y > 0.0 {
            clamp_y = clamp_y.max(upper_clamp(start_y + new_height + origin_y, max[1]));
        }
    }

    if let Some([min, max]) = child_extent {
        if affects_x && dist_x > 0.0 {
            clamp_x = clamp_x.max(upper_clamp(start_x + dist_x, min[0]));
        } else if !affects_x && dist_x < 0.0 {
            clamp_x = clamp_x.max(lower_clamp(start_x + new_width, max[0]));
        }
        if affects_y && dist_y > 0.0 {
            clamp_y = clamp_y.max(upper_clamp(start_y + dist_y, min[1]));
        } else if !affects_y && dist_y < 0.0 {
            clamp_y = clamp_y.max(lower_clamp(start_y + new_height, max[1]));
        }
    }

    if keep_aspect_ratio {
        if is_horizontal {
            clamp_x = clamp_x.max(size_clamp(new_width / ratio, min_height, max_height) * ratio);

            let grows_down = !affects_y && (!affects_x || is_diagonal);
            let to_bottom = new_width / ratio;
            let to_top = if affects_x { dist_x } else { -dist_x } / ratio;
            if let Some([min, max]) = extent {
                let clamp = if grows_down {
                    upper_clamp(start_y + origin_y + to_bottom, max[1])
                } else {
                    lower_clamp(start_y + origin_y + to_top, min[1])
                };
                clamp_x = clamp_x.max(clamp * ratio);
            }
            if let Some([min, max]) = child_extent {
                let clamp = if grows_down {
                    lower_clamp(start_y + to_bottom, max[1])
                } else {
                    upper_clamp(start_y + to_top, min[1])
                };
                clamp_x = clamp_x.max(clamp * ratio);
            }
        }

        if is_vertical {
            clamp_y = clamp_y.max(size_clamp(new_height * ratio, min_width, max_width) / ratio);

            let grows_right = !affects_x && (!affects_y || is_diagonal);
            let right = start_x + new_height * ratio;
            let left = start_x + if affects_y { dist_y } else { -dist_y } * ratio;
            if let Some([min, max]) = extent {
                let clamp = if grows_right {
                    upper_clamp(right + origin_x, max[0])
                } else {
                    lower_clamp(left + origin_x, min[0])
                };
                clamp_y = clamp_y.max(clamp / ratio);
            }
            if let Some([min, max]) = child_extent {
                let clamp = if grows_right {
                    lower_clamp(right, max[0])
                } else {
                    upper_clamp(left, min[0])
                };
                clamp_y = clamp_y.max(clamp / ratio);
            }
        }
    }

    dist_y += if dist_y < 0.0 { clamp_y } else { -clamp_y };
    dist_x += if dist_x < 0.0 { clamp_x } else { -clamp_x };

    if keep_aspect_ratio {
        if is_diagonal {
            let opposed = affects_x != affects_y;
            if new_width > new_height * ratio {
                dist_y = if opposed { -dist_x } else { dist_x } / ratio;
            } else {
                dist_x = if opposed { -dist_y } else { dist_y } * ratio;
            }
        } else if is_horizontal {
            dist_y = dist_x / ratio;
            affects_y = affects_x;
        } else {
            dist_x = dist_y * ratio;
            affects_x = affects_y;
        }
    }

    let grow_x = if affects_x { -dist_x } else { dist_x };
    let grow_y = if affects_y { -dist_y } else { dist_y };
    ResizeParams {
        width: start_width + grow_x,
        height: start_height + grow_y,
        x: node_origin[0] * grow_x + (start_x + if affects_x { dist_x } else { 0.0 }),
        y: node_origin[1] * grow_y + (start_y + if affects_y { dist_y } else { 0.0 }),
    }
}

/// What a control is allowed to do, see [`XYResizer::start`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResizerOptions {
    pub position: ControlPosition,
    pub boundaries: ResizeBoundaries,
    pub keep_aspect_ratio: bool,
    pub resize_direction: Option<ResizeControlDirection>,
}

/// Result of one [`XYResizer::drag`] step.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ResizeChange {
    pub position: Option<XYPosition>,
    pub dimensions: Option<Dimensions>,
    /// New positions of the children, so that they stay in place when the origin of the node moves.
    pub children: Vec<(String, XYPosition)>,
}

/// A running resize. The original wires these steps to d3-drag; here the view calls
/// [`start`](Self::start), [`drag`](Self::drag) and, when done, [`params`](Self::params).
///
/// Pointer positions are flow coordinates, already snapped to the grid if there is one.
#[derive(Debug, Clone)]
pub struct XYResizer {
    options: ResizerOptions,
    control: ControlDirection,
    start: ResizeStart,
    prev: ResizeParams,
    origin: NodeOrigin,
    expands_parent: bool,
    children: Vec<(String, XYPosition)>,
    extent: Option<CoordinateExtent>,
    child_extent: Option<CoordinateExtent>,
}

impl XYResizer {
    /// `None` if the node does not exist.
    pub fn start<D>(
        node_id: &str,
        options: ResizerOptions,
        node_lookup: &NodeLookup<D>,
        node_origin: NodeOrigin,
        pointer: XYPosition,
    ) -> Option<Self> {
        let node = node_lookup.get(node_id)?;
        let width = node.measured.width.unwrap_or(0.0);
        let height = node.measured.height.unwrap_or(0.0);
        let origin = node.origin.unwrap_or(node_origin);
        let absolute = node.internals.position_absolute;
        let parent = node.parent_id.as_ref().and_then(|id| node_lookup.get(id));
        let parent_position =
            parent.map_or_else(XYPosition::default, |p| p.internals.position_absolute);

        // `node.position` can lie outside of the extent, but the node is drawn at the clamped
        // absolute position. Start from what the user sees.
        let params = ResizeParams {
            x: absolute.x - parent_position.x + origin[0] * width,
            y: absolute.y - parent_position.y + origin[1] * height,
            width,
            height,
        };

        let extent = match node.extent {
            Some(NodeExtent::Coordinate(extent)) => Some(extent),
            Some(NodeExtent::Parent) => parent.map(|p| {
                [
                    [0.0, 0.0],
                    [
                        p.measured.width.unwrap_or(0.0),
                        p.measured.height.unwrap_or(0.0),
                    ],
                ]
            }),
            None => None,
        };

        let mut children = Vec::new();
        let mut child_extent: Option<CoordinateExtent> = None;
        for (id, child) in node_lookup {
            if child.parent_id.as_deref() != Some(node_id) {
                continue;
            }
            children.push((id.clone(), child.position));

            if child.extent == Some(NodeExtent::Parent) || child.expand_parent == Some(true) {
                let x = params.x + child.internals.position_absolute.x - absolute.x;
                let y = params.y + child.internals.position_absolute.y - absolute.y;
                let x2 = x + child.measured.width.unwrap_or(0.0);
                let y2 = y + child.measured.height.unwrap_or(0.0);
                child_extent = Some(match child_extent {
                    Some([min, max]) => [
                        [min[0].min(x), min[1].min(y)],
                        [max[0].max(x2), max[1].max(y2)],
                    ],
                    None => [[x, y], [x2, y2]],
                });
            }
        }

        Some(Self {
            options,
            control: get_control_direction(options.position),
            start: ResizeStart {
                params,
                pointer,
                aspect_ratio: width / height,
            },
            prev: params,
            origin,
            expands_parent: parent.is_some() && node.expand_parent == Some(true),
            children,
            extent,
            child_extent,
        })
    }

    /// Current geometry, what `onResizeStart` and `onResizeEnd` receive.
    pub fn params(&self) -> ResizeParams {
        self.prev
    }

    /// Moves the control to `pointer`. Returns `None` if nothing changes or `should_resize`,
    /// called with the next geometry and the direction, rejects the step.
    pub fn drag(
        &mut self,
        pointer: XYPosition,
        should_resize: impl FnOnce(ResizeParams, [i8; 2]) -> bool,
    ) -> Option<ResizeChange> {
        let prev = self.prev;
        let origin = self.origin;
        let next = get_dimensions_after_resize(
            self.start,
            self.control,
            pointer,
            self.options.boundaries,
            self.options.keep_aspect_ratio,
            origin,
            self.extent,
            self.child_extent,
        );

        let width_changed = next.width != prev.width;
        let height_changed = next.height != prev.height;
        if !width_changed && !height_changed {
            return None;
        }
        let x_changed = next.x != prev.x && width_changed;
        let y_changed = next.y != prev.y && height_changed;

        let mut change = ResizeChange::default();
        let mut params = prev;
        let mut start = self.start.params;

        if x_changed || y_changed || origin[0] == 1.0 || origin[1] == 1.0 {
            if x_changed {
                params.x = next.x;
            }
            if y_changed {
                params.y = next.y;
            }
            change.position = Some(XYPosition::new(params.x, params.y));
            change.children = self
                .children
                .iter()
                .map(|(id, position)| {
                    let x = position.x - (next.x - prev.x) + origin[0] * (next.width - prev.width);
                    let y =
                        position.y - (next.y - prev.y) + origin[1] * (next.height - prev.height);
                    (id.clone(), XYPosition::new(x, y))
                })
                .collect();
        }

        let direction = self.options.resize_direction;
        if direction != Some(ResizeControlDirection::Vertical) {
            params.width = next.width;
        }
        if direction != Some(ResizeControlDirection::Horizontal) {
            params.height = next.height;
        }
        change.dimensions = Some(Dimensions {
            width: params.width,
            height: params.height,
        });

        // the parent grows instead of the child leaving it at the top or left
        if let (true, Some(position)) = (self.expands_parent, change.position) {
            let x_limit = origin[0] * params.width;
            if position.x != 0.0 && position.x < x_limit {
                params.x = x_limit;
                start.x -= position.x - x_limit;
            }
            let y_limit = origin[1] * params.height;
            if position.y != 0.0 && position.y < y_limit {
                params.y = y_limit;
                start.y -= position.y - y_limit;
            }
        }

        if !should_resize(params, get_resize_direction(prev, params, self.control)) {
            return None;
        }

        self.prev = params;
        self.start.params = start;
        if change.position.is_some() {
            self.children.clone_from(&change.children);
        }
        Some(change)
    }
}

/// Node changes for one [`ResizeChange`], including those of a parent that has to grow.
/// Port of `onChange` in `NodeResizeControl.tsx`.
pub fn get_resize_node_changes<D>(
    node_id: &str,
    change: ResizeChange,
    resize_direction: Option<ResizeControlDirection>,
    node_lookup: &NodeLookup<D>,
    parent_lookup: &ParentLookup,
    node_origin: NodeOrigin,
) -> Vec<NodeChange<D>> {
    let mut changes = Vec::new();
    let mut position = change.position;

    if let Some(node) = node_lookup.get(node_id)
        && node.expand_parent == Some(true)
        && let Some(parent_id) = &node.parent_id
    {
        let origin = node.origin.unwrap_or(node_origin);
        let dimensions = change.dimensions.unwrap_or(Dimensions {
            width: node.measured.width.unwrap_or(0.0),
            height: node.measured.height.unwrap_or(0.0),
        });
        let absolute = evaluate_absolute_position(
            position.unwrap_or(node.position),
            dimensions,
            parent_id,
            node_lookup,
            origin,
        );
        let child = ParentExpandChild {
            id: node_id.into(),
            parent_id: parent_id.clone(),
            rect: Rect {
                x: absolute.x,
                y: absolute.y,
                width: dimensions.width,
                height: dimensions.height,
            },
        };
        changes = handle_expand_parent(&[child], node_lookup, parent_lookup, node_origin);

        // the parent grows to the top or left, so the child stops at its edge
        position = position.map(|p| XYPosition {
            x: p.x.max(origin[0] * dimensions.width),
            y: p.y.max(origin[1] * dimensions.height),
        });
    }

    changes.extend(position.map(|position| position_change(node_id, position)));
    changes.extend(change.dimensions.map(|dimensions| {
        NodeChange::Dimensions(DimensionChange {
            id: node_id.into(),
            dimensions: Some(dimensions),
            resizing: Some(true),
            set_attributes: Some(match resize_direction {
                None => SetAttributes::Both,
                Some(ResizeControlDirection::Horizontal) => SetAttributes::Width,
                Some(ResizeControlDirection::Vertical) => SetAttributes::Height,
            }),
        })
    }));
    changes.extend(
        change
            .children
            .into_iter()
            .map(|(id, position)| position_change(id, position)),
    );
    changes
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::types::{InternalNodeBase, Measured, NodeBase, NodeInternals};

    fn insert(lookup: &mut NodeLookup, node: NodeBase, absolute: [f64; 2], size: [f64; 2]) {
        lookup.insert(
            node.id.clone(),
            InternalNodeBase {
                measured: Measured {
                    width: Some(size[0]),
                    height: Some(size[1]),
                },
                internals: NodeInternals {
                    position_absolute: XYPosition::new(absolute[0], absolute[1]),
                    z: 0,
                    root_parent_index: None,
                    user_node: Arc::new(node),
                    handle_bounds: None,
                    is_parent: false,
                },
            },
        );
    }

    fn options(position: ControlPosition) -> ResizerOptions {
        ResizerOptions {
            position,
            boundaries: ResizeBoundaries::default(),
            keep_aspect_ratio: false,
            resize_direction: None,
        }
    }

    /// A 100x50 node at 10,20 with a child at 30,10 in it.
    fn lookup() -> NodeLookup {
        let mut lookup = NodeLookup::new();
        insert(
            &mut lookup,
            NodeBase::new("n", XYPosition::new(10.0, 20.0), ()),
            [10.0, 20.0],
            [100.0, 50.0],
        );
        let mut child = NodeBase::new("c", XYPosition::new(30.0, 10.0), ());
        child.parent_id = Some("n".into());
        child.extent = Some(NodeExtent::Parent);
        insert(&mut lookup, child, [40.0, 30.0], [20.0, 20.0]);
        lookup
    }

    fn resizer(options: ResizerOptions) -> XYResizer {
        XYResizer::start("n", options, &lookup(), [0.0, 0.0], XYPosition::default()).unwrap()
    }

    #[test]
    fn top_left_keeps_children_in_place_and_stops_at_them() {
        let mut resizer = resizer(options(ControlPosition::TopLeft));
        let change = resizer.drag(XYPosition::new(-10.0, -5.0), |_, direction| {
            assert_eq!(direction, [-1, -1]);
            true
        });
        assert_eq!(
            change,
            Some(ResizeChange {
                position: Some(XYPosition::new(0.0, 15.0)),
                dimensions: Some(Dimensions {
                    width: 110.0,
                    height: 55.0
                }),
                children: vec![("c".into(), XYPosition::new(40.0, 15.0))],
            })
        );

        resizer
            .drag(XYPosition::new(500.0, 500.0), |_, _| true)
            .unwrap();
        assert_eq!(
            resizer.params(),
            ResizeParams {
                x: 40.0,
                y: 30.0,
                width: 70.0,
                height: 40.0
            }
        );
    }

    #[test]
    fn rejected_step_changes_nothing() {
        let mut resizer = resizer(options(ControlPosition::BottomRight));
        let before = resizer.params();
        assert_eq!(
            resizer.drag(XYPosition::new(10.0, 10.0), |_, _| false),
            None
        );
        assert_eq!(resizer.params(), before);
    }

    #[test]
    fn respects_aspect_ratio_boundaries_and_direction() {
        let mut ratio = resizer(ResizerOptions {
            keep_aspect_ratio: true,
            boundaries: ResizeBoundaries {
                max_height: 60.0,
                ..Default::default()
            },
            ..options(ControlPosition::Right)
        });
        ratio.drag(XYPosition::new(100.0, 0.0), |_, _| true);
        assert_eq!((ratio.params().width, ratio.params().height), (120.0, 60.0));

        let mut horizontal = resizer(ResizerOptions {
            resize_direction: Some(ResizeControlDirection::Horizontal),
            ..options(ControlPosition::BottomRight)
        });
        horizontal.drag(XYPosition::new(7.0, 7.0), |_, _| true);
        assert_eq!(
            (horizontal.params().width, horizontal.params().height),
            (107.0, 50.0)
        );
    }

    #[test]
    fn missing_node() {
        let start = XYResizer::start(
            "x",
            options(ControlPosition::Right),
            &lookup(),
            [0.0, 0.0],
            XYPosition::default(),
        );
        assert!(start.is_none());
    }

    #[test]
    fn node_changes_grow_the_parent() {
        let mut lookup = lookup();
        let mut child = NodeBase::new("e", XYPosition::new(80.0, 10.0), ());
        child.parent_id = Some("n".into());
        child.expand_parent = Some(true);
        insert(&mut lookup, child, [90.0, 30.0], [20.0, 20.0]);
        let parents = [("n".to_string(), ["c".to_string(), "e".to_string()].into())].into();

        let mut resizer = XYResizer::start(
            "e",
            options(ControlPosition::Right),
            &lookup,
            [0.0, 0.0],
            XYPosition::default(),
        )
        .unwrap();
        let change = resizer
            .drag(XYPosition::new(30.0, 0.0), |_, _| true)
            .unwrap();
        let changes = get_resize_node_changes("e", change, None, &lookup, &parents, [0.0, 0.0]);

        let widths: Vec<_> = changes
            .iter()
            .filter_map(|change| match change {
                NodeChange::Dimensions(d) => Some((d.id.as_str(), d.dimensions.unwrap().width)),
                _ => None,
            })
            .collect();
        assert_eq!(widths, [("n", 130.0), ("e", 50.0)]);
    }
}
