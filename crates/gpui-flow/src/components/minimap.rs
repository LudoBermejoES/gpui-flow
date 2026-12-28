use std::{rc::Rc, sync::Arc};

use gpui::{
    AbsoluteLength, App, Bounds, Corners, DispatchPhase, Entity, Hitbox, HitboxBehavior, Hsla,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role, ScrollDelta,
    ScrollEvent, ScrollSource, SharedString, StyleRefinement, TouchDragEvent, TouchPhase, Window,
    canvas, div, fill, point, prelude::*, px, size,
};
use gpui_flow_core::{
    InternalNodeBase, MiniMapView, PanelPosition, Rect, XYPosition, get_internal_nodes_bounds,
    get_node_dimensions, minimap_pan,
};

use super::Panel;
use crate::{
    EdgeData, Flow, Node, NodeData, TransitionOptions, WheelUnit, handle::node_rect,
    interaction::past_slop, wheel_delta,
};

/// Color of a node on the minimap, `None` for the default.
pub type NodeColor<N> = Rc<dyn Fn(&Node<N>) -> Option<Hsla>>;
/// Paints a node instead of the built-in rectangle.
pub type MiniMapNodeRenderer<N> = Rc<dyn Fn(MiniMapNodeProps<N>, &mut Window, &mut App)>;
type OnClick = Rc<dyn Fn(XYPosition, &mut Window, &mut App)>;
type OnNodeClick<N> = Rc<dyn Fn(&Arc<Node<N>>, &mut Window, &mut App)>;

/// Lengths and bounds are in window pixels.
pub struct MiniMapNodeProps<N> {
    pub node: Arc<Node<N>>,
    pub bounds: Bounds<Pixels>,
    pub color: Hsla,
    pub border_radius: Pixels,
    pub stroke_color: Hsla,
    pub stroke_width: Pixels,
    pub selected: bool,
}

/// An overview of the flow and of the part that is visible.
///
/// Border, corners, shadow and margin are set with the methods of [`Styled`], the size with
/// `width` and `height`.
#[derive(IntoElement)]
pub struct MiniMap<N: NodeData, E: EdgeData = ()> {
    pub node_color: Option<NodeColor<N>>,
    pub node_stroke_color: Option<NodeColor<N>>,
    /// In flow units, like `node_stroke_width`.
    pub node_border_radius: f64,
    pub node_stroke_width: f64,
    pub node_component: Option<MiniMapNodeRenderer<N>>,
    pub bg_color: Option<Hsla>,
    pub mask_color: Option<Hsla>,
    pub mask_stroke_color: Option<Hsla>,
    /// In minimap pixels.
    pub mask_stroke_width: f64,
    pub position: PanelPosition,
    /// Gets the clicked flow position.
    pub on_click: Option<OnClick>,
    pub on_node_click: Option<OnNodeClick<N>>,
    /// Drag inside of the minimap to pan the flow.
    pub pannable: bool,
    /// Scroll inside of the minimap to zoom the flow.
    pub zoomable: bool,
    pub inverse_pan: bool,
    pub zoom_step: f64,
    /// Space around the flow.
    pub offset_scale: f64,
    pub width: f64,
    pub height: f64,
    /// Name of the map, instead of that of [`Flow::aria_labels`]. Empty for none.
    pub aria_label: Option<SharedString>,
    pub style: StyleRefinement,
    pub flow: Entity<Flow<N, E>>,
}

impl<N: NodeData, E: EdgeData> MiniMap<N, E> {
    pub fn new(flow: &Entity<Flow<N, E>>) -> Self {
        Self {
            node_color: None,
            node_stroke_color: None,
            node_border_radius: 5.0,
            node_stroke_width: 2.0,
            node_component: None,
            bg_color: None,
            mask_color: None,
            mask_stroke_color: None,
            mask_stroke_width: 1.0,
            position: PanelPosition::BottomRight,
            on_click: None,
            on_node_click: None,
            pannable: false,
            zoomable: false,
            inverse_pan: false,
            zoom_step: 1.0,
            offset_scale: 5.0,
            width: 200.0,
            height: 150.0,
            aria_label: None,
            style: StyleRefinement::default(),
            flow: flow.clone(),
        }
    }

    fn size(&self) -> [f64; 2] {
        [self.width, self.height]
    }

    pub(crate) fn view(&self, cx: &App) -> MiniMapView {
        let flow = self.flow.read(cx);
        let mut nodes = flow
            .node_lookup()
            .values()
            .filter(|node| node.hidden != Some(true))
            .peekable();
        let bounds = nodes
            .peek()
            .is_some()
            .then(|| get_internal_nodes_bounds(nodes));
        let pane = flow.dimensions();
        MiniMapView::new(
            bounds,
            flow.viewport(),
            [pane.width, pane.height],
            self.size(),
            self.offset_scale,
        )
    }

    /// The nodes on the minimap with their rects in flow coordinates.
    pub(crate) fn nodes(&self, cx: &App) -> Vec<(Arc<Node<N>>, Rect)> {
        let flow = self.flow.read(cx);
        let lookup = flow.node_lookup();
        flow.nodes()
            .iter()
            .filter_map(|node| lookup.get(&node.id))
            .filter(|node| is_shown(node))
            .map(|node| (node.internals.user_node.clone(), node_rect(node)))
            .collect()
    }

    /// `corners` are the round corners of the minimap, which gpui does not clip its content to.
    fn paint(
        &self,
        bounds: Bounds<Pixels>,
        corners: Corners<Pixels>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let theme = self.flow.read(cx).props.theme;
        let view = self.view(cx);
        let to_window = |rect: Rect| {
            let rect = view.flow_to_minimap(rect, self.size());
            Bounds::new(
                bounds.origin + point(px(rect.x as f32), px(rect.y as f32)),
                size(px(rect.width as f32), px(rect.height as f32)),
            )
        };
        let scaled = |length: f64| px((length * view.pixels_per_unit()) as f32);

        let nodes: Vec<_> = self
            .nodes(cx)
            .into_iter()
            .map(|(user_node, rect)| {
                let color = |color: &Option<NodeColor<N>>| color.as_ref()?(&user_node);
                MiniMapNodeProps {
                    bounds: to_window(rect),
                    color: color(&self.node_color).unwrap_or(theme.minimap_node),
                    border_radius: scaled(self.node_border_radius),
                    stroke_color: color(&self.node_stroke_color)
                        .unwrap_or(gpui::transparent_black()),
                    stroke_width: scaled(self.node_stroke_width),
                    selected: user_node.selected == Some(true),
                    node: user_node,
                }
            })
            .collect();
        for node in nodes {
            match &self.node_component {
                Some(component) => component(node, window, cx),
                None => paint_node(node, window),
            }
        }

        // everything but the visible part
        let visible = to_window(view.view_bb);
        let mask = self.mask_color.unwrap_or(theme.minimap_mask);
        let left = visible.left().clamp(bounds.left(), bounds.right());
        let right = visible.right().clamp(bounds.left(), bounds.right());
        let top = visible.top().clamp(bounds.top(), bounds.bottom());
        let bottom = visible.bottom().clamp(bounds.top(), bounds.bottom());
        for (from, to) in [
            (bounds.origin, point(bounds.right(), top)),
            (point(bounds.left(), top), point(left, bottom)),
            (point(right, top), point(bounds.right(), bottom)),
            (point(bounds.left(), bottom), bounds.bottom_right()),
        ] {
            let part = Bounds::from_corners(from, to);
            let radius = |corner: Point<Pixels>, of_part: Point<Pixels>, radius| {
                if corner == of_part { radius } else { px(0.0) }
            };
            window.paint_quad(fill(part, mask).corner_radii(Corners {
                top_left: radius(bounds.origin, part.origin, corners.top_left),
                top_right: radius(bounds.top_right(), part.top_right(), corners.top_right),
                bottom_left: radius(
                    bounds.bottom_left(),
                    part.bottom_left(),
                    corners.bottom_left,
                ),
                bottom_right: radius(
                    bounds.bottom_right(),
                    part.bottom_right(),
                    corners.bottom_right,
                ),
            }));
        }
        if let Some(color) = self.mask_stroke_color {
            // the stroke is given in pixels and scales with the view
            let width = scaled(self.mask_stroke_width * view.view_scale);
            window.paint_quad(
                gpui::outline(visible.dilate(width / 2.0), color, gpui::BorderStyle::Solid)
                    .border_widths(width),
            );
        }
    }

    fn listen(self, hitbox: Hitbox, press: Entity<Option<Press>>, window: &mut Window) {
        let this = Rc::new(self);

        // a finger does what the left button does
        window.on_mouse_event({
            let (this, hitbox, press) = (this.clone(), hitbox.clone(), press.clone());
            move |event: &TouchDragEvent, phase, window, cx| match event.phase {
                TouchPhase::Started => {
                    if phase == DispatchPhase::Bubble
                        && !window.default_prevented()
                        && hitbox.is_hovered(window)
                    {
                        window.prevent_default();
                        press.write(cx, Some(Press::at(event.position)));
                    }
                }
                _ if phase != DispatchPhase::Capture => {}
                TouchPhase::Moved => {
                    let held = press
                        .read(cx)
                        .is_some_and(|p| !p.moved && !past_slop(p.last, event.position));
                    if !held {
                        this.pan(&press, event.position, cx);
                    }
                }
                TouchPhase::Ended => {
                    this.release(&press, event.position, &hitbox, window, cx);
                }
                TouchPhase::Cancelled => press.write(cx, None),
            }
        });
        window.on_mouse_event({
            let (hitbox, press) = (hitbox.clone(), press.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Bubble
                    && event.button == MouseButton::Left
                    && hitbox.is_hovered(window)
                {
                    press.write(cx, Some(Press::at(event.position)));
                }
            }
        });
        // a drag goes on outside of the minimap
        window.on_mouse_event({
            let (this, press) = (this.clone(), press.clone());
            move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture
                    && event.pressed_button == Some(MouseButton::Left)
                {
                    this.pan(&press, event.position, cx);
                }
            }
        });
        window.on_mouse_event({
            let (this, hitbox) = (this.clone(), hitbox.clone());
            move |event: &MouseUpEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    this.release(&press, event.position, &hitbox, window, cx);
                }
            }
        });
        if this.zoomable {
            window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                // a finger that drags is no wheel
                if phase != DispatchPhase::Bubble
                    || event.source == ScrollSource::Touch
                    || !hitbox.should_handle_scroll(window)
                {
                    return;
                }
                let (delta, unit) = match event.delta {
                    ScrollDelta::Pixels(delta) => (delta.y.as_f32(), WheelUnit::Pixels),
                    ScrollDelta::Lines(delta) => (delta.y, WheelUnit::Lines),
                };
                let pinch_on_mac = cfg!(target_os = "macos") && event.modifiers.control;
                // gpui scrolls up with positive deltas, the zoom with negative ones
                let delta = wheel_delta(-f64::from(delta), unit, pinch_on_mac) * this.zoom_step;
                this.flow.update(cx, |flow, cx| {
                    flow.zoom_by(delta.exp2(), TransitionOptions::default(), cx)
                        .detach();
                });
                cx.stop_propagation();
            });
        }
    }

    /// The pointer that pressed the minimap moved.
    fn pan(&self, press: &Entity<Option<Press>>, position: Point<Pixels>, cx: &mut App) {
        let Some(Press { last, .. }) = *press.read(cx) else {
            return;
        };
        if position == last {
            return;
        }
        press.write(
            cx,
            Some(Press {
                last: position,
                moved: true,
            }),
        );
        if self.pannable {
            let delta = position - last;
            let delta = XYPosition::new(delta.x.as_f32().into(), delta.y.as_f32().into());
            let view_scale = self.view(cx).view_scale;
            self.flow.update(cx, |flow, cx| {
                let viewport = minimap_pan(flow.viewport(), delta, view_scale, self.inverse_pan);
                flow.set_viewport_constrained(viewport, cx);
            });
        }
    }

    /// The pointer that pressed the minimap is up: without a move, that is a click.
    fn release(
        &self,
        press: &Entity<Option<Press>>,
        position: Point<Pixels>,
        hitbox: &Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(released) = press.update(cx, |press, _| press.take()) else {
            return;
        };
        if !released.moved && hitbox.is_hovered(window) {
            self.click(position - hitbox.bounds.origin, window, cx);
        }
    }

    fn click(&self, at: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let at = XYPosition::new(at.x.as_f32().into(), at.y.as_f32().into());
        let at = self.view(cx).minimap_to_flow(at, self.size());
        if let Some(on_node_click) = &self.on_node_click {
            let flow = self.flow.read(cx);
            let lookup = flow.node_lookup();
            let node = flow
                .nodes()
                .iter()
                .rev()
                .filter_map(|node| lookup.get(&node.id))
                .filter(|node| is_shown(node))
                .find(|node| {
                    let rect = node_rect(node);
                    (rect.x..=rect.x + rect.width).contains(&at.x)
                        && (rect.y..=rect.y + rect.height).contains(&at.y)
                })
                .map(|node| node.internals.user_node.clone());
            if let Some(node) = node {
                on_node_click(&node, window, cx);
            }
        }
        // a click on a node bubbles up to the minimap
        if let Some(on_click) = &self.on_click {
            on_click(at, window, cx);
        }
    }
}

/// The left mouse button or a finger is down on the minimap.
#[derive(Clone, Copy)]
struct Press {
    last: Point<Pixels>,
    moved: bool,
}

impl Press {
    fn at(position: Point<Pixels>) -> Self {
        Self {
            last: position,
            moved: false,
        }
    }
}

fn is_shown<N: NodeData>(node: &InternalNodeBase<N>) -> bool {
    let size = get_node_dimensions(node);
    node.hidden != Some(true) && size.width != 0.0 && size.height != 0.0
}

fn paint_node<N>(node: MiniMapNodeProps<N>, window: &mut Window) {
    window.paint_quad(fill(node.bounds, node.color).corner_radii(node.border_radius));
    if !node.stroke_color.is_transparent() && node.stroke_width > px(0.0) {
        // svg strokes are centered on the outline
        let half = node.stroke_width / 2.0;
        window.paint_quad(
            gpui::outline(
                node.bounds.dilate(half),
                node.stroke_color,
                gpui::BorderStyle::Solid,
            )
            .border_widths(node.stroke_width)
            .corner_radii(node.border_radius + half),
        );
    }
}

impl<N: NodeData, E: EdgeData> Styled for MiniMap<N, E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for MiniMap<N, E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let press = window.use_keyed_state("minimap-press", cx, |_, _| None);
        let (width, height) = (px(self.width as f32), px(self.height as f32));
        let label = self
            .aria_label
            .clone()
            .unwrap_or_else(|| self.flow.read(cx).aria_labels().minimap_aria_label.into());
        let theme = self.flow.read(cx).props.theme;
        let mut style = StyleRefinement::default().rounded(theme.panel_radius);
        style.refine(&self.style);
        let mut panel = Panel::new(self.position);
        panel.style().margin = std::mem::take(&mut style.margin);
        // above the content and without taking up space, so that `width` and `height` stay right
        let mut border = div().absolute().inset_0();
        border.style().border_widths = std::mem::take(&mut style.border_widths);
        border.style().border_color = style.border_color.take();
        border.style().border_style = style.border_style.take();
        border.style().corner_radii = style.corner_radii.clone();
        let corners = Corners::<AbsoluteLength>::default()
            .refined(style.corner_radii.clone())
            .to_pixels(window.rem_size());

        let mut minimap = div().bg(self.bg_color.unwrap_or(theme.minimap));
        minimap.style().refine(&style);
        panel.child(
            minimap
                .id("minimap")
                .role(Role::Image)
                .when(!label.is_empty(), |map| map.aria_label(label))
                .relative()
                .w(width)
                .h(height)
                .overflow_hidden()
                .child(
                    canvas(
                        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                        move |bounds, hitbox, window, cx| {
                            self.paint(bounds, corners, window, cx);
                            self.listen(hitbox, press, window);
                        },
                    )
                    .size_full(),
                )
                .child(border),
        )
    }
}
