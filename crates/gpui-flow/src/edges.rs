//! What an edge is rendered with, the built-in edge types, and painting and hit testing of paths.

use std::{collections::HashMap, fmt, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Hsla, IntoElement, LineCap, LineJoin, PathBuilder, PathStyle, Pixels, Point,
    SharedString, StrokeOptions, StyleRefinement, Window, div, point, prelude::*, px, relative,
};
use gpui_flow_core::{
    ConnectionInProgress, ConnectionLineType, EdgeMarker, EdgeMarkerType, EdgePath, EdgePosition,
    EdgeStyle, GetBezierPathParams, GetSmoothStepPathParams, GetStraightPathParams, MarkerType,
    Path, PathCommand, PathOptions, Position, Viewport, XYPosition, get_bezier_edge_center,
    get_bezier_path, get_smooth_step_path, get_straight_path,
};

use crate::{Edge, EdgeData, FlowProps, FlowTheme, NodeData, style::scaled};

/// Props of an edge renderer, see `edge_types`. Positions are in flow coordinates.
pub struct EdgeProps<E> {
    pub edge: Arc<Edge<E>>,
    pub position: EdgePosition,
    pub selected: bool,
    /// `selectable` of the edge, its defaults and the flow.
    pub selectable: bool,
    pub deletable: bool,
}

/// Props of the renderer in `connection_line_component`. Positions are in flow coordinates.
pub struct ConnectionLineProps<'a, N> {
    pub position: EdgePosition,
    /// `None` while the pointer is not near a handle.
    pub is_valid: Option<bool>,
    /// The nodes and handles at both ends, and the position of the pointer.
    pub connection: &'a ConnectionInProgress<N>,
}

/// What an edge renderer returns.
#[derive(Clone, Debug)]
pub struct BaseEdge {
    pub path: EdgePath,
    /// Defaults to the colors of the theme.
    pub color: Option<Hsla>,
    /// Width in flow units.
    pub stroke_width: f64,
    /// Lengths of dashes and gaps in turn, in flow units.
    pub stroke_dasharray: Option<Vec<f64>>,
    pub stroke_linecap: LineCap,
    /// Width of the area that takes clicks, in flow units. `None` is that of the edge or of
    /// `default_edge_options`, then 20. xyflow's `BaseEdge` instead takes 20 unless a custom edge
    /// passes the width on.
    pub interaction_width: Option<f64>,
    /// Paints the line instead of the flow, e.g. for two lines side by side. Clicks still go by
    /// `path`.
    pub painter: Option<EdgePainter>,
    /// A custom edge has to pass on the style, the markers and the label of its edge.
    /// [`BaseEdge::from_edge`] does it.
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
            stroke_dasharray: None,
            stroke_linecap: LineCap::Butt,
            interaction_width: None,
            painter: None,
            marker_start: None,
            marker_end: None,
            label: None,
            label_renderers: Vec::new(),
        }
    }

    /// Takes over the style, the markers and the label of an edge, like the built-in types.
    pub fn from_edge<E>(edge: &Edge<E>, path: EdgePath) -> Self {
        let base = Self {
            marker_start: edge.marker_start.clone(),
            marker_end: edge.marker_end.clone(),
            label: EdgeText::from_edge(edge, &path),
            ..Self::new(path)
        };
        match &edge.style {
            Some(style) => base.with_style(style),
            None => base,
        }
    }

    /// Changes what the style sets.
    pub fn with_style(self, style: &EdgeStyle) -> Self {
        Self {
            color: style.stroke.or(self.color),
            stroke_width: style.stroke_width.unwrap_or(self.stroke_width),
            stroke_dasharray: style.stroke_dasharray.clone().or(self.stroke_dasharray),
            stroke_linecap: style.stroke_linecap.unwrap_or(self.stroke_linecap),
            ..self
        }
    }
}

type PaintEdge = Rc<dyn Fn(&EdgePaintProps, &mut Window, &mut App)>;

/// Paints the line of an edge, see [`BaseEdge::painter`].
#[derive(Clone)]
pub struct EdgePainter(pub(crate) PaintEdge);

impl EdgePainter {
    pub fn new(paint: impl Fn(&EdgePaintProps, &mut Window, &mut App) + 'static) -> Self {
        Self(Rc::new(paint))
    }
}

impl fmt::Debug for EdgePainter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EdgePainter").finish_non_exhaustive()
    }
}

/// What an [`EdgePainter`] gets.
pub struct EdgePaintProps<'a> {
    /// In flow coordinates.
    pub path: &'a Path,
    /// The line as the flow would paint it. `stroke` and `stroke_width` are always set.
    pub style: EdgeStyle,
    pub viewport: Viewport,
    /// Window position of the pane.
    pub(crate) origin: Point<Pixels>,
    /// Seconds since the start of the animation of an animated edge.
    pub(crate) animated: Option<f64>,
}

impl EdgePaintProps<'_> {
    /// Converts a flow position to a window position, for painting with the methods of the window.
    pub fn to_window(&self, position: XYPosition) -> Point<Pixels> {
        to_window(position, self.origin, self.viewport)
    }

    /// Paints any path in flow coordinates. What `style` leaves out comes from
    /// [`style`](Self::style), and it moves if the edge is animated.
    pub fn paint_path(&self, path: &Path, style: EdgeStyle, window: &mut Window) {
        let style = style.or(&self.style);
        let stroke = Stroke {
            color: style.stroke.unwrap_or_default(),
            width: style.stroke_width.unwrap_or(1.0),
            cap: style.stroke_linecap.unwrap_or(LineCap::Butt),
            dash: self.dash(style.stroke_dasharray),
        };
        paint_path(path, &stroke, self.origin, self.viewport, window);
    }

    /// `stroke-dasharray: 5; animation: dashdraw 0.5s linear infinite` for animated edges.
    fn dash(&self, pattern: Option<Vec<f64>>) -> Option<Dash> {
        let mut pattern = pattern.or_else(|| self.animated.map(|_| vec![5.0]))?;
        if pattern.len() % 2 == 1 {
            pattern.extend_from_within(..);
        }
        let period: f64 = pattern.iter().sum();
        // SVG draws a solid line for invalid patterns. Below half a pixel it looks solid anyway.
        let valid = pattern.iter().all(|length| *length >= 0.0)
            && period.is_finite()
            && period * self.viewport.zoom >= 0.5;
        // 10 units in 0.5s, at the same speed for all patterns
        let moved = self.animated.map_or(0.0, |seconds| 20.0 * seconds);
        valid.then(|| Dash {
            offset: (-moved).rem_euclid(period),
            pattern,
        })
    }
}

/// A marker for [`EdgeMarkerType::Custom`]. Add it
/// to `markers` of the flow.
#[derive(Clone, Debug)]
pub struct CustomMarker {
    /// In flow units. The edge ends at 0, 0 and comes from the left. At the start of an edge the
    /// marker is turned around.
    pub path: Path,
    pub fill: MarkerPaint,
    pub stroke: MarkerPaint,
    pub stroke_width: f64,
}

impl CustomMarker {
    /// Filled with the color of the edge.
    pub fn new(path: Path) -> Self {
        Self {
            path,
            fill: MarkerPaint::Edge,
            stroke: MarkerPaint::None,
            stroke_width: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MarkerPaint {
    #[default]
    None,
    /// The color of the edge, `context-stroke` in SVG.
    Edge,
    Color(Hsla),
}

impl MarkerPaint {
    fn color(self, edge: Hsla) -> Option<Hsla> {
        match self {
            Self::None => None,
            Self::Edge => Some(edge),
            Self::Color(color) => Some(color),
        }
    }
}

/// A text centered at a flow position. It belongs to its edge, so clicks on its
/// background are clicks on the edge.
///
/// Lengths in the styles are flow units, they scale with the zoom.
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
            label_style: edge.label_style.clone().unwrap_or_default(),
            label_bg_style: edge.label_bg_style.clone().unwrap_or_default(),
            ..text
        })
    }

    pub(crate) fn render(&self, theme: &FlowTheme, zoom: f64) -> AnyElement {
        let length = |length: f64| px((length * zoom) as f32);
        let mut text = div()
            .whitespace_nowrap()
            .text_size(length(10.0))
            .line_height(relative(1.2))
            .text_color(theme.edge_label)
            .child(self.label.clone());
        text.style().refine(&scaled(&self.label_style, zoom as f32));
        let mut background = div();
        if self.label_show_bg {
            background = background
                .px(length(self.label_bg_padding[0]))
                .py(length(self.label_bg_padding[1]))
                .rounded(length(self.label_bg_border_radius))
                .bg(theme.edge_label_background);
            background
                .style()
                .refine(&scaled(&self.label_bg_style, zoom as f32));
        }
        background.child(text).into_any_element()
    }
}

pub type RenderEdgeLabel = Rc<dyn Fn(&mut Window, &mut App) -> AnyElement>;

/// Any element centered at a flow position. Set it in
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

/// A bezier curve with its control points halfway between the ends.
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
    edge_path_with(line_type, position, PathOptions::default())
}

/// [`get_edge_path`] with the `path_options` of an edge.
pub(crate) fn edge_path_with(
    line_type: ConnectionLineType,
    position: EdgePosition,
    options: PathOptions,
) -> EdgePath {
    let EdgePosition {
        source_x,
        source_y,
        target_x,
        target_y,
        source_position,
        target_position,
    } = position;
    let step = |border_radius, step_position| {
        get_smooth_step_path(GetSmoothStepPathParams {
            source_x,
            source_y,
            source_position,
            target_x,
            target_y,
            target_position,
            border_radius,
            offset: options
                .offset
                .unwrap_or(GetSmoothStepPathParams::default().offset),
            step_position,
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
            curvature: options
                .curvature
                .unwrap_or(GetBezierPathParams::default().curvature),
        }),
        ConnectionLineType::Straight => get_straight_path(GetStraightPathParams {
            source_x,
            source_y,
            target_x,
            target_y,
        }),
        // `StepEdge` passes on only the offset
        ConnectionLineType::Step => step(0.0, 0.5),
        ConnectionLineType::SmoothStep => step(
            options.border_radius.unwrap_or(5.0),
            options.step_position.unwrap_or(0.5),
        ),
        ConnectionLineType::SimpleBezier => get_simple_bezier_path(position),
    }
}

/// The built-in type with this name.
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

struct Stroke {
    color: Hsla,
    /// In flow units.
    width: f64,
    cap: LineCap,
    dash: Option<Dash>,
}

/// `stroke-dasharray` and `stroke-dashoffset`, in flow units.
struct Dash {
    /// Dashes and gaps in turn, an even number of them. Their sum is not 0.
    pattern: Vec<f64>,
    offset: f64,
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
    let lines = flatten(&path.path);
    let distances = lines.iter().map(|line| distance_to_line(line, position));
    distances.fold(f64::INFINITY, f64::min)
}

/// One polyline has its own caps, so joints are only looked for inside of it.
fn distance_to_line(line: &[XYPosition], position: XYPosition) -> f64 {
    let segments: Vec<_> = line.windows(2).filter(|pair| pair[0] != pair[1]).collect();
    // where the position is along each segment, 0 at its start and 1 at its end
    let along: Vec<_> = segments
        .iter()
        .map(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let (dx, dy) = (b.x - a.x, b.y - a.y);
            ((position.x - a.x) * dx + (position.y - a.y) * dy) / (dx * dx + dy * dy)
        })
        .collect();
    let mut closest = f64::INFINITY;
    for (index, (pair, &t)) in segments.iter().zip(&along).enumerate() {
        let (a, b) = (pair[0], pair[1]);
        // The stroke has butt caps in the browser: nothing beyond its ends is hit. Past the end
        // of a segment, only the joint to the next one is left.
        let joint = t > 1.0 && along.get(index + 1).is_some_and(|&next| next < 0.0);
        if (0.0..=1.0).contains(&t) || joint {
            let t = t.min(1.0);
            let (x, y) = (a.x + t * (b.x - a.x), a.y + t * (b.y - a.y));
            closest = closest.min((position.x - x).hypot(position.y - y));
        }
    }
    closest
}

pub(crate) fn points_of(path: &Path) -> impl Iterator<Item = XYPosition> {
    path.0.iter().flat_map(|command| {
        let (first, second, to) = match *command {
            PathCommand::MoveTo(to) | PathCommand::LineTo(to) => (None, None, to),
            PathCommand::QuadTo { control, to } => (Some(control), None, to),
            PathCommand::CubicTo {
                source_control,
                target_control,
                to,
            } => (Some(source_control), Some(target_control), to),
        };
        [first, second, Some(to)].into_iter().flatten()
    })
}

/// Whether a line of `width` flow units along these points can show within `clip`. A curve stays
/// within its control points. What cannot show is not tessellated, which costs far more than this.
pub(crate) fn reaches(
    points: impl Iterator<Item = XYPosition>,
    width: f64,
    clip: gpui::Bounds<Pixels>,
    origin: Point<Pixels>,
    viewport: Viewport,
) -> bool {
    let (mut min, mut max) = (
        XYPosition::new(f64::INFINITY, f64::INFINITY),
        XYPosition::new(f64::NEG_INFINITY, f64::NEG_INFINITY),
    );
    for point in points {
        (min.x, min.y) = (min.x.min(point.x), min.y.min(point.y));
        (max.x, max.y) = (max.x.max(point.x), max.y.max(point.y));
    }
    // a miter goes out up to 4 half widths, and a pixel for the antialiasing
    let reach = px((2.0 * width * viewport.zoom) as f32 + 1.0);
    let (min, max) = (
        to_window(min, origin, viewport),
        to_window(max, origin, viewport),
    );
    max.x + reach >= clip.left()
        && min.x - reach <= clip.right()
        && max.y + reach >= clip.top()
        && min.y - reach <= clip.bottom()
}

/// Paints a path. `origin` is the window position of the pane.
fn paint_path(
    path: &Path,
    stroke: &Stroke,
    origin: Point<Pixels>,
    viewport: Viewport,
    window: &mut Window,
) {
    let clip = window.content_mask().bounds;
    if !reaches(points_of(path), stroke.width, clip, origin, viewport) {
        return;
    }
    let map = |position| to_window(position, origin, viewport);
    let mut builder = PathBuilder::default().with_style(PathStyle::Stroke(StrokeOptions {
        line_width: (stroke.width * viewport.zoom) as f32,
        line_cap: stroke.cap,
        ..StrokeOptions::default()
    }));
    if let Some(dash) = &stroke.dash {
        // PathBuilder::dash_array has no offset, which the animation needs
        for piece in flatten(path).iter().flat_map(|line| dash_line(line, dash)) {
            builder.move_to(map(piece[0]));
            for &position in &piece[1..] {
                builder.line_to(map(position));
            }
        }
    } else {
        add_path(&mut builder, path, map);
    }
    build_and_paint(builder, stroke.color, window);
}

fn add_path(builder: &mut PathBuilder, path: &Path, map: impl Fn(XYPosition) -> Point<Pixels>) {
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

fn to_window(position: XYPosition, origin: Point<Pixels>, viewport: Viewport) -> Point<Pixels> {
    origin
        + point(
            px((position.x * viewport.zoom + viewport.x) as f32),
            px((position.y * viewport.zoom + viewport.y) as f32),
        )
}

#[cfg(test)]
thread_local! {
    /// Each path that was handed to gpui.
    pub(crate) static PAINTED: std::cell::RefCell<Vec<gpui::Path>> = Default::default();
}

fn build_and_paint(builder: PathBuilder, color: Hsla, window: &mut Window) {
    match builder.build() {
        Ok(path) => {
            // gpui drops what is clipped itself, so only this tells what was left out
            #[cfg(test)]
            PAINTED.with_borrow_mut(|painted| painted.push(path.clone()));
            window.paint_path(path, color);
        }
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

/// The points of an arrow in flow coordinates and the width of its line.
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

impl PathEnd {
    fn marker(self, base: &BaseEdge) -> Option<&EdgeMarkerType> {
        match self {
            Self::Start => base.marker_start.as_ref(),
            Self::End => base.marker_end.as_ref(),
        }
    }
}

/// How a flow paints markers, from its props.
pub(crate) struct Markers {
    pub custom: Rc<HashMap<String, CustomMarker>>,
    pub default_color: Option<Hsla>,
    pub theme: FlowTheme,
}

impl Markers {
    pub(crate) fn of<N: NodeData, E: EdgeData>(props: &FlowProps<N, E>) -> Self {
        Self {
            custom: props.markers.clone(),
            default_color: props.default_marker_color,
            theme: props.theme,
        }
    }
}

/// A built-in marker as it is painted.
pub(crate) struct MarkerLook {
    /// In flow coordinates.
    pub points: [XYPosition; 3],
    /// Of its line, in flow units.
    pub width: f64,
    pub color: Hsla,
    pub closed: bool,
}

/// `None` if that end has no built-in marker.
pub(crate) fn marker_look(
    base: &BaseEdge,
    edge_color: Hsla,
    end: PathEnd,
    markers: &Markers,
) -> Option<MarkerLook> {
    let Some(EdgeMarkerType::Marker(marker)) = end.marker(base) else {
        return None;
    };
    let (points, width) = marker_shape(&base.path.path, end, marker, base.stroke_width)?;
    let color = match marker.color.as_deref() {
        Some(color) => match gpui::Rgba::try_from(color) {
            Ok(color) => color.into(),
            Err(error) => {
                log::warn!("invalid marker color {color:?}: {error}");
                markers.theme.edge
            }
        },
        None => markers.default_color.unwrap_or(edge_color),
    };
    Some(MarkerLook {
        points,
        width,
        color,
        closed: marker.r#type == MarkerType::ArrowClosed,
    })
}

/// Paints the marker at an end of an edge.
pub(crate) fn paint_marker(
    base: &BaseEdge,
    edge_color: Hsla,
    end: PathEnd,
    markers: &Markers,
    origin: Point<Pixels>,
    viewport: Viewport,
    window: &mut Window,
) {
    if let Some(EdgeMarkerType::Custom(id)) = end.marker(base) {
        if let Some(marker) = markers.custom.get(id)
            && let Some(at) = path_end(&base.path.path, end)
        {
            paint_custom_marker(marker, at, end, edge_color, origin, viewport, window);
        }
        return;
    }
    let Some(MarkerLook {
        points,
        width,
        color,
        closed,
    }) = marker_look(base, edge_color, end, markers)
    else {
        return;
    };
    let clip = window.content_mask().bounds;
    if !reaches(points.into_iter(), width, clip, origin, viewport) {
        return;
    }
    let points = points.map(|position| to_window(position, origin, viewport));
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

fn paint_custom_marker(
    marker: &CustomMarker,
    (at, direction): (XYPosition, f64),
    end: PathEnd,
    edge_color: Hsla,
    origin: Point<Pixels>,
    viewport: Viewport,
    window: &mut Window,
) {
    let path = place_marker(&marker.path, at, direction, end);
    let map = |position| to_window(position, origin, viewport);
    let clip = window.content_mask().bounds;
    if let Some(color) = marker.fill.color(edge_color)
        && reaches(points_of(&path), 0.0, clip, origin, viewport)
    {
        let mut builder = PathBuilder::fill();
        add_path(&mut builder, &path, map);
        build_and_paint(builder, color, window);
    }
    if let Some(color) = marker.stroke.color(edge_color) {
        let stroke = Stroke {
            color,
            width: marker.stroke_width,
            cap: LineCap::Round,
            dash: None,
        };
        paint_path(&path, &stroke, origin, viewport, window);
    }
}

/// Moves a marker to an end of an edge, pointing away from the edge.
fn place_marker(path: &Path, at: XYPosition, direction: f64, end: PathEnd) -> Path {
    let angle = match end {
        PathEnd::Start => direction + std::f64::consts::PI,
        PathEnd::End => direction,
    };
    let (sin, cos) = angle.sin_cos();
    path.map(|XYPosition { x, y }| XYPosition {
        x: at.x + x * cos - y * sin,
        y: at.y + x * sin + y * cos,
    })
}

/// Splits a polyline into its visible dashes.
fn dash_line(line: &[XYPosition], dash: &Dash) -> Vec<Vec<XYPosition>> {
    let Dash { pattern, offset } = dash;
    // dashes have even indices, gaps odd ones
    let mut index = 0;
    let mut passed = *offset;
    while passed >= pattern[index] {
        passed -= pattern[index];
        index = (index + 1) % pattern.len();
    }
    let mut left = pattern[index] - passed;
    let mut pieces = Vec::new();
    let mut piece = if index % 2 == 0 {
        vec![line[0]]
    } else {
        Vec::new()
    };
    for pair in line.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        let length = (b.x - a.x).hypot(b.y - a.y);
        let mut done = 0.0;
        while done < length {
            let step = left.min(length - done);
            let at_switch = step == left;
            done = if at_switch { done + step } else { length };
            let t = done / length;
            let end = XYPosition {
                x: a.x + (b.x - a.x) * t,
                y: a.y + (b.y - a.y) * t,
            };
            if index % 2 == 0 {
                piece.push(end);
            }
            if !at_switch {
                left -= step;
                continue;
            }
            if index % 2 == 0 {
                pieces.push(std::mem::take(&mut piece));
            } else {
                piece = vec![end];
            }
            index = (index + 1) % pattern.len();
            left = pattern[index];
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

    /// Both ends of a curve can be outside while its belly shows, and a thick line beside the
    /// pane still reaches into it.
    #[test]
    fn a_line_is_only_left_out_if_nothing_of_it_can_show() {
        let clip = gpui::Bounds {
            origin: point(px(0.0), px(0.0)),
            size: gpui::size(px(800.0), px(600.0)),
        };
        let shows = |points: &[(f64, f64)], width, zoom| {
            let points = points.iter().map(|&(x, y)| XYPosition::new(x, y));
            let viewport = Viewport {
                zoom,
                ..Viewport::default()
            };
            reaches(points, width, clip, clip.origin, viewport)
        };
        // ends left of the pane, the curve reaches into it
        let at = XYPosition::new;
        let start = PathCommand::MoveTo(at(-50.0, 100.0));
        let to = at(-50.0, 500.0);
        for curve in [
            PathCommand::QuadTo {
                control: at(400.0, 300.0),
                to,
            },
            PathCommand::CubicTo {
                source_control: at(400.0, 100.0),
                target_control: at(400.0, 500.0),
                to,
            },
        ] {
            let path = Path(vec![start, curve]);
            let viewport = Viewport::default();
            assert!(reaches(points_of(&path), 1.0, clip, clip.origin, viewport));
        }
        assert!(shows(&[(810.0, 0.0), (810.0, 600.0)], 20.0, 1.0));
        // the miter of a sharp corner reaches 37 out of it, more than 3 half widths
        assert!(shows(
            &[(930.0, 272.0), (830.0, 300.0), (930.0, 328.0)],
            20.0,
            1.0
        ));
        assert!(!shows(&[(810.0, 0.0), (810.0, 600.0)], 1.0, 1.0));
        assert!(shows(&[(810.0, 0.0), (810.0, 600.0)], 1.0, 0.5));
        assert!(!shows(&[(100.0, -100.0), (700.0, -10.0)], 1.0, 1.0));
    }

    fn pos(x: f64, y: f64) -> XYPosition {
        XYPosition { x, y }
    }

    #[test]
    fn a_path_that_bends_back_is_hit_beside_its_end() {
        let ends = EdgePosition {
            source_x: 0.0,
            source_y: 0.0,
            target_x: 90.0,
            target_y: 10.0,
            source_position: Position::Bottom,
            target_position: Position::Top,
        };
        let mut path = get_edge_path(ConnectionLineType::Straight, ends);
        path.path.0 = vec![
            PathCommand::MoveTo(pos(0.0, 0.0)),
            PathCommand::LineTo(pos(100.0, 0.0)),
            PathCommand::LineTo(pos(100.0, 10.0)),
            PathCommand::LineTo(pos(90.0, 10.0)),
        ];
        // beyond the end of the last segment, which is closer than the first one
        assert_eq!(distance_to_path(&path, pos(85.0, 8.0)), 8.0);
        // between two subpaths there are two caps and no joint
        path.path.0 = vec![
            PathCommand::MoveTo(pos(0.0, 0.0)),
            PathCommand::LineTo(pos(100.0, 0.0)),
            PathCommand::MoveTo(pos(110.0, 0.0)),
            PathCommand::LineTo(pos(200.0, 0.0)),
        ];
        assert_eq!(distance_to_path(&path, pos(105.0, 1.0)), f64::INFINITY);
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
            // the stroke ends with the path
            for (x, y) in [(0.0, -1.0), (100.0, 101.0)] {
                assert!(distance_to_path(&path, pos(x, y)) > 40.0, "{line_type:?}");
            }
            assert!(distance_to_path(&path, pos(100.0, 0.0)) > 40.0);
        }
    }

    #[test]
    fn dashes_cover_half_of_the_line_and_follow_the_offset() {
        let line = [pos(0.0, 0.0), pos(12.0, 0.0), pos(30.0, 0.0)];
        let spans = |pattern: &[f64], offset| -> Vec<(f64, f64)> {
            let pattern = pattern.to_vec();
            dash_line(&line, &Dash { pattern, offset })
                .iter()
                .map(|piece| (piece[0].x.round(), piece[piece.len() - 1].x.round()))
                .collect()
        };
        let even = [5.0, 5.0];
        assert_eq!(spans(&even, 0.0), [(0.0, 5.0), (10.0, 15.0), (20.0, 25.0)]);
        assert_eq!(spans(&even, 5.0), [(5.0, 10.0), (15.0, 20.0), (25.0, 30.0)]);
        assert_eq!(spans(&even, 2.0)[0], (0.0, 3.0));
        let dash_dot = [8.0, 3.0, 2.0, 3.0];
        let expected = [(0.0, 8.0), (11.0, 13.0), (16.0, 24.0), (27.0, 29.0)];
        assert_eq!(spans(&dash_dot, 0.0), expected);
        assert_eq!(spans(&dash_dot, 12.0)[0], (0.0, 1.0));
    }

    #[test]
    fn dash_patterns_follow_svg() {
        let path = Path::default();
        let dash = |pattern: Option<&[f64]>, animated| {
            let props = EdgePaintProps {
                path: &path,
                style: EdgeStyle::default(),
                viewport: Viewport::default(),
                origin: Point::default(),
                animated,
            };
            let dash = props.dash(pattern.map(<[f64]>::to_vec));
            dash.map(|dash| (dash.pattern, dash.offset))
        };
        assert_eq!(dash(None, None), None);
        assert_eq!(dash(None, Some(0.125)), Some((vec![5.0, 5.0], 7.5)));
        let odd = dash(Some(&[1.0, 2.0, 3.0]), None);
        assert_eq!(odd, Some((vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0], 0.0)));
        for solid in [&[][..], &[0.0], &[4.0, -1.0], &[f64::NAN]] {
            assert_eq!(dash(Some(solid), None), None, "{solid:?}");
        }
    }

    #[test]
    fn custom_markers_turn_with_the_edge() {
        let marker = Path(vec![PathCommand::MoveTo(pos(-10.0, 2.0))]);
        let place = |direction, end| {
            let placed = place_marker(&marker, pos(100.0, 50.0), direction, end);
            let PathCommand::MoveTo(to) = placed.0[0] else {
                unreachable!()
            };
            (to.x.round(), to.y.round())
        };
        assert_eq!(place(0.0, PathEnd::End), (90.0, 52.0));
        assert_eq!(place(0.0, PathEnd::Start), (110.0, 48.0));
        assert_eq!(
            place(std::f64::consts::FRAC_PI_2, PathEnd::End),
            (98.0, 40.0)
        );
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
