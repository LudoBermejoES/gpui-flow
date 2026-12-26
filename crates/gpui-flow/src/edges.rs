//! What an edge is rendered with, the built-in edge types, and painting and hit testing of paths.

use std::sync::Arc;

use gpui::{Hsla, PathBuilder, Pixels, Point, Window, point, px};
use gpui_flow_core::{
    ConnectionLineType, EdgePath, EdgePosition, GetBezierPathParams, GetSmoothStepPathParams,
    GetStraightPathParams, Path, PathCommand, Position, Viewport, XYPosition,
    get_bezier_edge_center, get_bezier_path, get_smooth_step_path, get_straight_path,
};

use crate::Edge;

/// Props of an edge renderer, see `edge_types`. Positions are in flow coordinates.
pub struct EdgeProps<E> {
    pub edge: Arc<Edge<E>>,
    pub position: EdgePosition,
    pub selected: bool,
}

/// What an edge renderer returns, `<BaseEdge />` upstream.
#[derive(Clone, Debug)]
pub struct BaseEdge {
    pub path: EdgePath,
    /// Defaults to the colors of the theme.
    pub color: Option<Hsla>,
    /// Width in flow units.
    pub stroke_width: f64,
}

impl BaseEdge {
    pub fn new(path: EdgePath) -> Self {
        Self {
            path,
            color: None,
            stroke_width: 1.0,
        }
    }
}

/// `getSimpleBezierPath` from the react package.
pub fn get_simple_bezier_path(position: EdgePosition) -> EdgePath {
    let source = XYPosition::new(position.source_x, position.source_y);
    let target = XYPosition::new(position.target_x, position.target_y);
    let control = |side, from: XYPosition, to: XYPosition| match side {
        Position::Left | Position::Right => XYPosition::new(0.5 * (from.x + to.x), from.y),
        Position::Top | Position::Bottom => XYPosition::new(from.x, 0.5 * (from.y + to.y)),
    };
    let source_control = control(position.source_position, source, target);
    let target_control = control(position.target_position, target, source);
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

/// The path of a built-in edge or connection line.
pub fn get_edge_path(line_type: ConnectionLineType, position: EdgePosition) -> EdgePath {
    let EdgePosition {
        source_x,
        source_y,
        target_x,
        target_y,
        source_position,
        target_position,
    } = position;
    let step = |border_radius| {
        get_smooth_step_path(GetSmoothStepPathParams {
            source_x,
            source_y,
            source_position,
            target_x,
            target_y,
            target_position,
            border_radius,
            ..GetSmoothStepPathParams::default()
        })
    };
    match line_type {
        ConnectionLineType::Bezier => get_bezier_path(GetBezierPathParams {
            source_x,
            source_y,
            source_position,
            target_x,
            target_y,
            target_position,
            ..GetBezierPathParams::default()
        }),
        ConnectionLineType::Straight => get_straight_path(GetStraightPathParams {
            source_x,
            source_y,
            target_x,
            target_y,
        }),
        ConnectionLineType::Step => step(0.0),
        ConnectionLineType::SmoothStep => step(5.0),
        ConnectionLineType::SimpleBezier => get_simple_bezier_path(position),
    }
}

/// The built-in type with this name, `builtinEdgeTypes` upstream.
pub(crate) fn built_in_type(name: &str) -> Option<ConnectionLineType> {
    Some(match name {
        "default" => ConnectionLineType::Bezier,
        "straight" => ConnectionLineType::Straight,
        "step" => ConnectionLineType::Step,
        "smoothstep" => ConnectionLineType::SmoothStep,
        "simplebezier" => ConnectionLineType::SimpleBezier,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Stroke {
    pub color: Hsla,
    /// In flow units.
    pub width: f64,
    pub dash: Option<Dash>,
}

/// `stroke-dasharray: length` with a `stroke-dashoffset`, in flow units.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Dash {
    pub length: f64,
    pub offset: f64,
}

/// The path as polylines, one per `MoveTo`.
fn flatten(path: &Path) -> Vec<Vec<XYPosition>> {
    // shortcut: a fixed number of steps, corners become visible on curves longer than ~2000px;
    // make it depend on the length if edges get that long
    const STEPS: usize = 32;
    let mut lines: Vec<Vec<XYPosition>> = Vec::new();
    for command in &path.0 {
        if let PathCommand::MoveTo(to) = command {
            lines.push(vec![*to]);
            continue;
        }
        let Some(line) = lines.last_mut() else {
            continue;
        };
        let from = line[line.len() - 1];
        let mut curve = |c1: XYPosition, c2: XYPosition, to: XYPosition| {
            line.extend((1..=STEPS).map(|step| {
                let t = step as f64 / STEPS as f64;
                let u = 1.0 - t;
                let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                XYPosition {
                    x: a * from.x + b * c1.x + c * c2.x + d * to.x,
                    y: a * from.y + b * c1.y + c * c2.y + d * to.y,
                }
            }));
        };
        match *command {
            PathCommand::MoveTo(_) => {}
            PathCommand::LineTo(to) => line.push(to),
            PathCommand::QuadTo { control, to } => {
                // the same curve with two control points
                let toward = |end: XYPosition| XYPosition {
                    x: end.x + 2.0 / 3.0 * (control.x - end.x),
                    y: end.y + 2.0 / 3.0 * (control.y - end.y),
                };
                curve(toward(from), toward(to), to);
            }
            PathCommand::CubicTo {
                source_control,
                target_control,
                to,
            } => curve(source_control, target_control, to),
        }
    }
    lines
}

/// Distance from a flow position to a path.
pub(crate) fn distance_to_path(path: &EdgePath, position: XYPosition) -> f64 {
    flatten(&path.path)
        .iter()
        .flat_map(|line| line.windows(2))
        .map(|pair| distance_to_segment(position, pair[0], pair[1]))
        .fold(f64::INFINITY, f64::min)
}

fn distance_to_segment(p: XYPosition, a: XYPosition, b: XYPosition) -> f64 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let length2 = dx * dx + dy * dy;
    let t = if length2 == 0.0 {
        0.0
    } else {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / length2).clamp(0.0, 1.0)
    };
    (p.x - a.x - t * dx).hypot(p.y - a.y - t * dy)
}

/// Paints a path. `origin` is the window position of the pane.
pub(crate) fn paint_path(
    path: &Path,
    stroke: Stroke,
    origin: Point<Pixels>,
    viewport: Viewport,
    window: &mut Window,
) {
    let map = |p: XYPosition| {
        origin
            + point(
                px((p.x * viewport.zoom + viewport.x) as f32),
                px((p.y * viewport.zoom + viewport.y) as f32),
            )
    };
    let mut builder = PathBuilder::stroke(px((stroke.width * viewport.zoom) as f32));
    if let Some(dash) = stroke.dash {
        // PathBuilder::dash_array has no offset, which the animation needs
        for piece in flatten(path).iter().flat_map(|line| dash_line(line, dash)) {
            builder.move_to(map(piece[0]));
            for &position in &piece[1..] {
                builder.line_to(map(position));
            }
        }
    } else {
        for command in &path.0 {
            match *command {
                PathCommand::MoveTo(to) => builder.move_to(map(to)),
                PathCommand::LineTo(to) => builder.line_to(map(to)),
                PathCommand::QuadTo { control, to } => builder.curve_to(map(to), map(control)),
                PathCommand::CubicTo {
                    source_control,
                    target_control,
                    to,
                } => builder.cubic_bezier_to(map(to), map(source_control), map(target_control)),
            }
        }
    }
    match builder.build() {
        Ok(path) => window.paint_path(path, stroke.color),
        Err(error) => log::warn!("could not build the path of an edge: {error}"),
    }
}

/// Splits a polyline into its visible dashes.
fn dash_line(line: &[XYPosition], dash: Dash) -> Vec<Vec<XYPosition>> {
    let period = dash.length * 2.0;
    let mut phase = dash.offset.rem_euclid(period);
    let mut pieces = Vec::new();
    let mut piece = if phase < dash.length {
        vec![line[0]]
    } else {
        Vec::new()
    };
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b.x - a.x).hypot(b.y - a.y);
        let mut done = 0.0;
        while done < length {
            let visible = phase < dash.length;
            let until_switch = if visible { dash.length } else { period } - phase;
            let step = until_switch.min(length - done);
            let at_switch = step == until_switch;
            done = if at_switch { done + step } else { length };
            let t = done / length;
            let end = XYPosition {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
            if visible {
                piece.push(end);
            }
            match (at_switch, visible) {
                (true, true) => {
                    pieces.push(std::mem::take(&mut piece));
                    phase = dash.length;
                }
                (true, false) => {
                    piece = vec![end];
                    phase = 0.0;
                }
                (false, _) => phase += step,
            }
        }
    }
    if piece.len() > 1 {
        pieces.push(piece);
    }
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pos(x: f64, y: f64) -> XYPosition {
        XYPosition { x, y }
    }

    #[test]
    fn measures_the_distance_to_the_curve() {
        let position = EdgePosition {
            source_x: 0.0,
            source_y: 0.0,
            target_x: 100.0,
            target_y: 100.0,
            source_position: Position::Bottom,
            target_position: Position::Top,
        };
        for line_type in [
            ConnectionLineType::Bezier,
            ConnectionLineType::Straight,
            ConnectionLineType::Step,
            ConnectionLineType::SmoothStep,
            ConnectionLineType::SimpleBezier,
        ] {
            let path = get_edge_path(line_type, position);
            for (x, y) in [(0.0, 0.0), (50.0, 50.0), (100.0, 100.0)] {
                assert!(distance_to_path(&path, pos(x, y)) < 1e-6, "{line_type:?}");
            }
            assert!((distance_to_path(&path, pos(0.0, -10.0)) - 10.0).abs() < 1e-9);
            assert!(distance_to_path(&path, pos(100.0, 0.0)) > 40.0);
        }
    }

    #[test]
    fn dashes_cover_half_of_the_line_and_follow_the_offset() {
        let line = [pos(0.0, 0.0), pos(12.0, 0.0), pos(30.0, 0.0)];
        let spans = |offset| -> Vec<(f64, f64)> {
            dash_line(
                &line,
                Dash {
                    length: 5.0,
                    offset,
                },
            )
            .iter()
            .map(|piece| (piece[0].x.round(), piece[piece.len() - 1].x.round()))
            .collect()
        };
        assert_eq!(spans(0.0), [(0.0, 5.0), (10.0, 15.0), (20.0, 25.0)]);
        assert_eq!(spans(5.0), [(5.0, 10.0), (15.0, 20.0), (25.0, 30.0)]);
        assert_eq!(spans(2.0)[0], (0.0, 3.0));
    }
}
