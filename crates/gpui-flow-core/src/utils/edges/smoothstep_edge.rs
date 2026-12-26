use super::{EdgePath, Path, PathCommand, get_edge_center};
use crate::types::{Position, XYPosition};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GetSmoothStepPathParams {
    pub source_x: f64,
    pub source_y: f64,
    /// Default: `Position::Bottom`
    pub source_position: Position,
    pub target_x: f64,
    pub target_y: f64,
    /// Default: `Position::Top`
    pub target_position: Position,
    /// Default: 5
    pub border_radius: f64,
    pub center_x: Option<f64>,
    pub center_y: Option<f64>,
    /// Default: 20
    pub offset: f64,
    /// Where the bend occurs along the path: 0 at the source, 1 at the target. Default: 0.5
    pub step_position: f64,
}

impl Default for GetSmoothStepPathParams {
    fn default() -> Self {
        Self {
            source_x: 0.0,
            source_y: 0.0,
            source_position: Position::Bottom,
            target_x: 0.0,
            target_y: 0.0,
            target_position: Position::Top,
            border_radius: 5.0,
            center_x: None,
            center_y: None,
            offset: 20.0,
            step_position: 0.5,
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

fn get(point: XYPosition, axis: Axis) -> f64 {
    match axis {
        Axis::X => point.x,
        Axis::Y => point.y,
    }
}

fn along(axis: Axis, value: f64) -> XYPosition {
    match axis {
        Axis::X => XYPosition::new(value, 0.0),
        Axis::Y => XYPosition::new(0.0, value),
    }
}

fn add(a: XYPosition, b: XYPosition) -> XYPosition {
    XYPosition::new(a.x + b.x, a.y + b.y)
}

fn handle_direction(position: Position) -> XYPosition {
    match position {
        Position::Left => XYPosition::new(-1.0, 0.0),
        Position::Right => XYPosition::new(1.0, 0.0),
        Position::Top => XYPosition::new(0.0, -1.0),
        Position::Bottom => XYPosition::new(0.0, 1.0),
    }
}

/// Main axis of the edge and the direction (1 or -1) from source to target on it.
fn get_direction(source: XYPosition, source_position: Position, target: XYPosition) -> (Axis, f64) {
    let axis = match source_position {
        Position::Left | Position::Right => Axis::X,
        Position::Top | Position::Bottom => Axis::Y,
    };
    let is_forward = get(source, axis) < get(target, axis);
    (axis, if is_forward { 1.0 } else { -1.0 })
}

fn distance(a: XYPosition, b: XYPosition) -> f64 {
    ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt()
}

/// Checks if b lies on the straight segment from a to c, including b == c.
fn is_between(a: XYPosition, b: XYPosition, c: XYPosition) -> bool {
    (a.x == b.x && b.x == c.x && (b.y - a.y) * (c.y - b.y) >= 0.0)
        || (a.y == b.y && b.y == c.y && (b.x - a.x) * (c.x - b.x) >= 0.0)
}

/// With this function we try to mimic an orthogonal edge routing behaviour.
/// It's not as good as a real orthogonal edge routing, but it's faster and good enough as a default
/// for step and smooth step edges. Returns the points and the center of the edge.
fn get_points(
    source: XYPosition,
    target: XYPosition,
    params: &GetSmoothStepPathParams,
) -> (Vec<XYPosition>, XYPosition) {
    let GetSmoothStepPathParams {
        source_position,
        target_position,
        offset,
        step_position,
        ..
    } = *params;
    let source_dir = handle_direction(source_position);
    let target_dir = handle_direction(target_position);
    let source_gapped = XYPosition::new(
        source.x + source_dir.x * offset,
        source.y + source_dir.y * offset,
    );
    let target_gapped = XYPosition::new(
        target.x + target_dir.x * offset,
        target.y + target_dir.y * offset,
    );
    let (axis, curr_dir) = get_direction(source_gapped, source_position, target_gapped);
    let is_source_dir = get(source_dir, axis) == curr_dir;

    let points: Vec<XYPosition>;
    let center: XYPosition;
    let mut gapped_source = source_gapped;
    let mut gapped_target = target_gapped;

    if get(source_dir, axis) * get(target_dir, axis) == -1.0 {
        // opposite handle positions, default case. The step position affects the main axis only
        let step = |main_axis, source: f64, target: f64| {
            if axis == main_axis {
                source + (target - source) * step_position
            } else {
                (source + target) / 2.0
            }
        };
        let default_x = step(Axis::X, source_gapped.x, target_gapped.x);
        let default_y = step(Axis::Y, source_gapped.y, target_gapped.y);
        center = XYPosition::new(
            params.center_x.unwrap_or(default_x),
            params.center_y.unwrap_or(default_y),
        );

        //    --->
        //    |
        // >---
        let vertical_split = vec![
            XYPosition::new(center.x, source_gapped.y),
            XYPosition::new(center.x, target_gapped.y),
        ];
        //    |
        //  ---
        //  |
        let horizontal_split = vec![
            XYPosition::new(source_gapped.x, center.y),
            XYPosition::new(target_gapped.x, center.y),
        ];

        points = if is_source_dir == (axis == Axis::X) {
            vertical_split
        } else {
            horizontal_split
        };
    } else {
        // sourceTarget means we take x from source and y from target, targetSource is the opposite
        let source_target = XYPosition::new(source_gapped.x, target_gapped.y);
        let target_source = XYPosition::new(target_gapped.x, source_gapped.y);
        // this handles edges with same handle positions
        let mut point = if is_source_dir == (axis == Axis::X) {
            target_source
        } else {
            source_target
        };

        if source_position == target_position {
            let diff = (get(source, axis) - get(target, axis)).abs();

            // if an edge goes from right to right for example (source_position == target_position)
            // and the distance between source.x and target.x is less than the offset, the added
            // point and the gapped source/target will overlap. This leads to a weird edge path.
            // To avoid this we add a gap offset to the source/target
            if diff <= offset {
                let gap_offset = (offset - 1.0).min(offset - diff);
                let towards = |gapped: XYPosition, handle: XYPosition| {
                    let sign = if get(gapped, axis) > get(handle, axis) {
                        -1.0
                    } else {
                        1.0
                    };
                    add(gapped, along(axis, sign * gap_offset))
                };
                if is_source_dir {
                    gapped_source = towards(source_gapped, source);
                } else {
                    gapped_target = towards(target_gapped, target);
                }
            }
        } else {
            // these are conditions for handling mixed handle positions like Right -> Bottom
            let opposite = if axis == Axis::X { Axis::Y } else { Axis::X };
            let is_same_dir = get(source_dir, axis) == get(target_dir, opposite);
            let source_oppo = get(source_gapped, opposite);
            let target_oppo = get(target_gapped, opposite);
            let flip_source_target = if (get(source_dir, axis) == 1.0) == is_same_dir {
                source_oppo < target_oppo
            } else {
                source_oppo > target_oppo
            };

            if flip_source_target {
                point = if axis == Axis::X {
                    source_target
                } else {
                    target_source
                };
            }
        }

        let max_distance = |get: fn(XYPosition) -> f64| {
            (get(gapped_source) - get(point))
                .abs()
                .max((get(gapped_target) - get(point)).abs())
        };

        // we want to place the label on the longest segment of the edge
        center = if max_distance(|p| p.x) >= max_distance(|p| p.y) {
            XYPosition::new((gapped_source.x + gapped_target.x) / 2.0, point.y)
        } else {
            XYPosition::new(point.x, (gapped_source.y + gapped_target.y) / 2.0)
        };
        points = vec![point];
    }

    let mut path_points: Vec<XYPosition> = Vec::with_capacity(6);
    let route = [source, gapped_source]
        .into_iter()
        .chain(points)
        .chain([gapped_target, target]);
    for point in route {
        // drop b if the path runs straight through it, otherwise it would shrink the bend of the next corner
        if let [.., a, b] = path_points[..]
            && is_between(a, b, point)
        {
            path_points.pop();
        }
        path_points.push(point);
    }

    (path_points, center)
}

fn push_bend(path: &mut Vec<PathCommand>, a: XYPosition, b: XYPosition, c: XYPosition, size: f64) {
    let XYPosition { x, y } = b;

    // no bend
    if (a.x == x && x == c.x) || (a.y == y && y == c.y) {
        path.push(PathCommand::LineTo(b));
        return;
    }

    let bend_size = (distance(a, b) / 2.0).min(distance(b, c) / 2.0).min(size);
    let x_dir = if a.x < c.x { 1.0 } else { -1.0 };
    let y_dir = if a.y < c.y { 1.0 } else { -1.0 };

    let (from, to) = if a.y == y {
        // first segment is horizontal
        (
            XYPosition::new(x - bend_size * x_dir, y),
            XYPosition::new(x, y + bend_size * y_dir),
        )
    } else {
        (
            XYPosition::new(x, y - bend_size * y_dir),
            XYPosition::new(x + bend_size * x_dir, y),
        )
    };
    path.push(PathCommand::LineTo(from));
    path.push(PathCommand::QuadTo { control: b, to });
}

/// Returns everything you need to render a stepped path between two nodes. The `border_radius` can
/// be used to choose how rounded the corners of those steps are.
pub fn get_smooth_step_path(params: GetSmoothStepPathParams) -> EdgePath {
    let source = XYPosition::new(params.source_x, params.source_y);
    let target = XYPosition::new(params.target_x, params.target_y);
    let (points, label) = get_points(source, target, &params);
    let [_, _, offset_x, offset_y] = get_edge_center(source, target);

    let mut path = vec![PathCommand::MoveTo(points[0])];
    for window in points.windows(3) {
        push_bend(
            &mut path,
            window[0],
            window[1],
            window[2],
            params.border_radius,
        );
    }
    path.push(PathCommand::LineTo(points[points.len() - 1]));

    EdgePath {
        path: Path(path),
        label_x: label.x,
        label_y: label.y,
        offset_x,
        offset_y,
    }
}
