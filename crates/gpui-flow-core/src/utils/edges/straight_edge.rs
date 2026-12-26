use super::{EdgePath, Path, PathCommand, get_edge_center};
use crate::types::XYPosition;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GetStraightPathParams {
    pub source_x: f64,
    pub source_y: f64,
    pub target_x: f64,
    pub target_y: f64,
}

/// Calculates the straight line path between two points.
pub fn get_straight_path(params: GetStraightPathParams) -> EdgePath {
    let source = XYPosition::new(params.source_x, params.source_y);
    let target = XYPosition::new(params.target_x, params.target_y);
    let [label_x, label_y, offset_x, offset_y] = get_edge_center(source, target);

    EdgePath {
        path: Path(vec![
            PathCommand::MoveTo(source),
            PathCommand::LineTo(target),
        ]),
        label_x,
        label_y,
        offset_x,
        offset_y,
    }
}
