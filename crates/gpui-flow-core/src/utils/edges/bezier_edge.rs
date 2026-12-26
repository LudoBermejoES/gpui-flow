use super::{EdgePath, Path, PathCommand};
use crate::types::{Position, XYPosition};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GetBezierPathParams {
    pub source_x: f64,
    pub source_y: f64,
    /// Default: `Position::Bottom`
    pub source_position: Position,
    pub target_x: f64,
    pub target_y: f64,
    /// Default: `Position::Top`
    pub target_position: Position,
    /// Default: 0.25
    pub curvature: f64,
}

impl Default for GetBezierPathParams {
    fn default() -> Self {
        Self {
            source_x: 0.0,
            source_y: 0.0,
            source_position: Position::Bottom,
            target_x: 0.0,
            target_y: 0.0,
            target_position: Position::Top,
            curvature: 0.25,
        }
    }
}

/// Returns `[centerX, centerY, offsetX, offsetY]`.
pub fn get_bezier_edge_center(
    source: XYPosition,
    target: XYPosition,
    source_control: XYPosition,
    target_control: XYPosition,
) -> [f64; 4] {
    // cubic bezier t=0.5 mid point, not the actual mid point, but easy to calculate
    // https://stackoverflow.com/questions/67516101/how-to-find-distance-mid-point-of-bezier-curve
    let center_x =
        source.x * 0.125 + source_control.x * 0.375 + target_control.x * 0.375 + target.x * 0.125;
    let center_y =
        source.y * 0.125 + source_control.y * 0.375 + target_control.y * 0.375 + target.y * 0.125;

    [
        center_x,
        center_y,
        (center_x - source.x).abs(),
        (center_y - source.y).abs(),
    ]
}

fn calculate_control_offset(distance: f64, curvature: f64) -> f64 {
    if distance >= 0.0 {
        0.5 * distance
    } else {
        curvature * 25.0 * (-distance).sqrt()
    }
}

fn get_control_with_curvature(
    pos: Position,
    from: XYPosition,
    to: XYPosition,
    curvature: f64,
) -> XYPosition {
    let XYPosition { x, y } = from;
    let offset = |distance| calculate_control_offset(distance, curvature);
    match pos {
        Position::Left => XYPosition::new(x - offset(x - to.x), y),
        Position::Right => XYPosition::new(x + offset(to.x - x), y),
        Position::Top => XYPosition::new(x, y - offset(y - to.y)),
        Position::Bottom => XYPosition::new(x, y + offset(to.y - y)),
    }
}

/// Returns everything you need to render a bezier edge between two nodes.
pub fn get_bezier_path(params: GetBezierPathParams) -> EdgePath {
    let source = XYPosition::new(params.source_x, params.source_y);
    let target = XYPosition::new(params.target_x, params.target_y);
    let source_control =
        get_control_with_curvature(params.source_position, source, target, params.curvature);
    let target_control =
        get_control_with_curvature(params.target_position, target, source, params.curvature);
    let [label_x, label_y, offset_x, offset_y] =
        get_bezier_edge_center(source, target, source_control, target_control);

    EdgePath {
        path: Path(vec![
            PathCommand::MoveTo(source),
            PathCommand::CubicTo {
                source_control,
                target_control,
                to: target,
            },
        ]),
        label_x,
        label_y,
        offset_x,
        offset_y,
    }
}
