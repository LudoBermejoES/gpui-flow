//! What an edge is rendered with, the built-in edge types, and painting and hit testing of paths.

use std::{fmt, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Hsla, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point,
    SharedString, StrokeOptions, StyleRefinement, Window, div, point, prelude::*, px, relative,
};
use gpui_flow_core::{
    ConnectionLineType, EdgeMarker, EdgeMarkerType, EdgePath, EdgePosition, GetBezierPathParams,
    GetSmoothStepPathParams, GetStraightPathParams, MarkerType, Path, PathCommand, Position,
    Viewport, XYPosition, get_bezier_edge_center, get_bezier_path, get_smooth_step_path,
    get_straight_path,
};

use crate::{Edge, FlowTheme};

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
    /// A custom edge has to pass on the markers and the label of its edge, like upstream.
    /// Custom marker ids are not drawn, gpui has no SVG definitions they could refer to.
    pub marker_start: Option<EdgeMarkerType>,
    pub marker_end: Option<EdgeMarkerType>,
    pub label: Option<EdgeText>,
    /// Elements on the edge, above all edges and below the nodes.
    pub label_renderers: Vec<EdgeLabelRenderer>,
}

impl BaseEdge {
    pub fn new(path: EdgePath) -> Self {
        Self {
            path,
            color: None,
            stroke_width: 1.0,
            marker_start: None,
            marker_end: None,
            label: None,
            label_renderers: Vec::new(),
        }
    }
}

/// `<EdgeText />`: a text centered at a flow position. It belongs to its edge, so clicks on its
/// background are clicks on the edge.
///
/// Lengths in rem scale with the zoom, lengths in pixels do not.
#[derive(Clone, Debug)]
pub struct EdgeText {
    pub x: f64,
    pub y: f64,
    pub label: SharedString,
    pub label_style: StyleRefinement,
    pub label_show_bg: bool,
    pub label_bg_style: StyleRefinement,
    /// Horizontal and vertical padding in flow units.
    pub label_bg_padding: [f64; 2],
    pub label_bg_border_radius: f64,
}

impl EdgeText {
    pub fn new(x: f64, y: f64, label: impl Into<SharedString>) -> Self {
        Self {
            x,
            y,
            label: label.into(),
            label_style: StyleRefinement::default(),
            label_show_bg: true,
            label_bg_style: StyleRefinement::default(),
            label_bg_padding: [2.0, 4.0],
            label_bg_border_radius: 2.0,
        }
    }

    /// The label of an edge at the label position of its path.
    pub fn from_edge<E>(edge: &Edge<E>, path: &EdgePath) -> Option<Self> {
        let label = edge.label.clone().filter(|label| !label.is_empty())?;
        let text = Self::new(path.label_x, path.label_y, label);
        Some(Self {
            label_show_bg: edge.label_show_bg.unwrap_or(text.label_show_bg),
            label_bg_padding: edge.label_bg_padding.unwrap_or(text.label_bg_padding),
            label_bg_border_radius: edge
                .label_bg_border_radius
                .unwrap_or(text.label_bg_border_radius),
            ..text
        })
    }

    pub(crate) fn render(&self, theme: &FlowTheme, zoom: f64) -> AnyElement {
        let scaled = |length: f64| px((length * zoom) as f32);
        let mut text = div()
            .whitespace_nowrap()
            .text_size(scaled(10.0))
            .line_height(relative(1.2))
            .text_color(theme.edge_label)
            .child(self.label.clone());
        text.style().refine(&self.label_style);
        let mut background = div();
        if self.label_show_bg {
            background = background
                .px(scaled(self.label_bg_padding[0]))
                .py(scaled(self.label_bg_padding[1]))
                .rounded(scaled(self.label_bg_border_radius))
                .bg(theme.edge_label_background);
            background.style().refine(&self.label_bg_style);
        }
        background.child(text).into_any_element()
    }
}

pub type RenderEdgeLabel = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// `<EdgeLabelRenderer />`: any element centered at a flow position. Set it in
/// [`BaseEdge::label_renderers`].
///
/// Lengths in rem scale with the zoom, lengths in pixels do not. An element that should not let
/// the pointer through to the flow needs `.occlude()`.
#[derive(Clone)]
pub struct EdgeLabelRenderer {
    pub x: f64,
    pub y: f64,
    pub render: RenderEdgeLabel,
}

impl EdgeLabelRenderer {
    pub fn new<Element: IntoElement>(
        x: f64,
        y: f64,
        render: impl Fn(&mut Window, &mut App) -> Element + 'static,
    ) -> Self {
        Self {
            x,
            y,
            render: Rc::new(move |window, cx| render(window, cx).into_any_element()),
        }
    }
}

impl fmt::Debug for EdgeLabelRenderer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EdgeLabelRenderer")
            .field("x", &self.x)
            .field("y", &self.y)
            .finish_non_exhaustive()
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
    let map = |position| to_window(position, origin, viewport);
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
    build_and_paint(builder, stroke.color, window);
}

fn to_window(position: XYPosition, origin: Point<Pixels>, viewport: Viewport) -> Point<Pixels> {
    origin
        + point(
            px((position.x * viewport.zoom + viewport.x) as f32),
            px((position.y * viewport.zoom + viewport.y) as f32),
        )
}

fn build_and_paint(builder: PathBuilder, color: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => window.paint_path(path, color),
        Err(error) => log::warn!("could not build the path of an edge: {error}"),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PathEnd {
    Start,
    End,
}

/// Position and direction (in radians) of an end of a path, both along the path.
fn path_end(path: &Path, end: PathEnd) -> Option<(XYPosition, f64)> {
    let mut points = Vec::new();
    for command in &path.0 {
        match *command {
            PathCommand::MoveTo(to) | PathCommand::LineTo(to) => points.push(to),
            PathCommand::QuadTo { control, to } => points.extend([control, to]),
            PathCommand::CubicTo {
                source_control,
                target_control,
                to,
            } => points.extend([source_control, target_control, to]),
        }
    }
    if end == PathEnd::End {
        points.reverse();
    }
    let at = *points.first()?;
    // a curve is tangent to the line to its first control point that is somewhere else
    let next = points.iter().find(|&&next| next != at).copied();
    let angle = next.map_or(0.0, |next| match end {
        PathEnd::Start => (next.y - at.y).atan2(next.x - at.x),
        PathEnd::End => (at.y - next.y).atan2(at.x - next.x),
    });
    Some((at, angle))
}

/// The points of an arrow in flow coordinates and the width of its line, `<Marker />` and
/// `MarkerSymbols` upstream.
fn marker_shape(
    path: &Path,
    end: PathEnd,
    marker: &EdgeMarker,
    edge_width: f64,
) -> Option<([XYPosition; 3], f64)> {
    let (at, direction) = path_end(path, end)?;
    let angle = match marker.orient.as_deref().unwrap_or("auto-start-reverse") {
        "auto-start-reverse" if end == PathEnd::Start => direction + std::f64::consts::PI,
        "auto-start-reverse" | "auto" => direction,
        // shortcut: only degrees, parse the other CSS angle units when someone needs them
        fixed => {
            let degrees: f64 = fixed.trim_end_matches("deg").parse().unwrap_or(0.0);
            degrees.to_radians()
        }
    };
    let units = match marker.marker_units.as_deref() {
        Some("userSpaceOnUse") => 1.0,
        _ => edge_width,
    };
    // the view box is 20 wide and high and keeps its aspect ratio
    let size = marker
        .width
        .unwrap_or(12.5)
        .min(marker.height.unwrap_or(12.5));
    let scale = size / 20.0 * units;
    let (sin, cos) = angle.sin_cos();
    let points = [(-5.0, -4.0), (0.0, 0.0), (-5.0, 4.0)].map(|(x, y)| XYPosition {
        x: at.x + scale * (x * cos - y * sin),
        y: at.y + scale * (x * sin + y * cos),
    });
    (scale > 0.0).then(|| (points, marker.stroke_width.unwrap_or(1.0) * scale))
}

/// Paints the marker at an end of an edge.
pub(crate) fn paint_marker(
    base: &BaseEdge,
    end: PathEnd,
    default_color: Option<Hsla>,
    theme: &FlowTheme,
    origin: Point<Pixels>,
    viewport: Viewport,
    window: &mut Window,
) {
    let marker = match end {
        PathEnd::Start => &base.marker_start,
        PathEnd::End => &base.marker_end,
    };
    let Some(EdgeMarkerType::Marker(marker)) = marker else {
        return;
    };
    let Some((points, width)) = marker_shape(&base.path.path, end, marker, base.stroke_width)
    else {
        return;
    };
    let color = match marker.color.as_deref() {
        Some(color) => match gpui::Rgba::try_from(color) {
            Ok(color) => color.into(),
            Err(error) => {
                log::warn!("invalid marker color {color:?}: {error}");
                theme.edge
            }
        },
        None => default_color.unwrap_or(theme.edge),
    };
    let points = points.map(|position| to_window(position, origin, viewport));
    let closed = marker.r#type == MarkerType::ArrowClosed;
    let draw = |mut builder: PathBuilder, window: &mut Window| {
        builder.move_to(points[0]);
        builder.line_to(points[1]);
        builder.line_to(points[2]);
        if closed {
            builder.line_to(points[0]);
        }
        build_and_paint(builder, color, window);
    };
    if closed {
        draw(PathBuilder::fill(), window);
    }
    let stroke = PathStyle::Stroke(StrokeOptions {
        line_width: (width * viewport.zoom) as f32,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..StrokeOptions::default()
    });
    draw(PathBuilder::default().with_style(stroke), window);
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

    /// The points of an arrow of scale 1 on an edge that leaves downwards and arrives rightwards.
    fn arrow(end: PathEnd, marker: EdgeMarker, edge_width: f64) -> [(f64, f64); 3] {
        let path = get_edge_path(
            ConnectionLineType::Bezier,
            EdgePosition {
                source_x: 0.0,
                source_y: 0.0,
                target_x: 100.0,
                target_y: 100.0,
                source_position: Position::Bottom,
                target_position: Position::Left,
            },
        );
        let (points, _) = marker_shape(&path.path, end, &marker, edge_width).unwrap();
        points.map(|p| (p.x.round(), p.y.round()))
    }

    #[test]
    fn arrows_point_away_from_the_edge() {
        let marker = EdgeMarker {
            width: Some(20.0),
            height: Some(20.0),
            ..EdgeMarker::new(MarkerType::Arrow)
        };
        let oriented = |orient: &str| EdgeMarker {
            orient: Some(orient.into()),
            ..marker.clone()
        };
        let right = [(95.0, 96.0), (100.0, 100.0), (95.0, 104.0)];
        assert_eq!(arrow(PathEnd::End, marker.clone(), 1.0), right);
        let up = [(-4.0, 5.0), (0.0, 0.0), (4.0, 5.0)];
        assert_eq!(arrow(PathEnd::Start, marker.clone(), 1.0), up);
        let down = [(4.0, -5.0), (0.0, 0.0), (-4.0, -5.0)];
        assert_eq!(arrow(PathEnd::Start, oriented("auto"), 1.0), down);
        assert_eq!(arrow(PathEnd::Start, oriented("90"), 1.0), down);

        // twice the width of the edge is twice the arrow, except in user space
        let large = [(90.0, 92.0), (100.0, 100.0), (90.0, 108.0)];
        assert_eq!(arrow(PathEnd::End, marker.clone(), 2.0), large);
        let user_space = EdgeMarker {
            marker_units: Some("userSpaceOnUse".into()),
            ..marker
        };
        assert_eq!(arrow(PathEnd::End, user_space, 2.0), right);
    }

    #[test]
    fn the_direction_skips_points_at_the_same_place() {
        let path = Path(vec![
            PathCommand::MoveTo(pos(0.0, 0.0)),
            PathCommand::LineTo(pos(0.0, 0.0)),
            PathCommand::LineTo(pos(0.0, 9.0)),
            PathCommand::LineTo(pos(0.0, 9.0)),
        ]);
        let down = std::f64::consts::FRAC_PI_2;
        assert_eq!(path_end(&path, PathEnd::Start), Some((pos(0.0, 0.0), down)));
        assert_eq!(path_end(&path, PathEnd::End), Some((pos(0.0, 9.0), down)));
    }
}
