//! The element that lays out and paints a [`Flow`]: edges, nodes, layers and selection.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, CursorStyle, DispatchPhase, Element,
    ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollEvent, SharedString, Size, Style, TouchDragEvent, TouchPhase, Window, div, point,
    prelude::*, px, relative, size,
};
use gpui_flow_core::*;

use crate::{
    BaseEdge, EdgeData, Flow, LayerPosition, NodeData, NodeProps, Target,
    a11y::HandleRects,
    edges::{EdgePaintProps, EdgePainter, Markers, PathEnd, paint_marker},
    flow::RenderedItem,
    handle::node_rect,
    interaction::Gesture,
    nodes::{BuiltInNode, HandleCollector, RenderedHandle, RenderedHandles},
};

/// The type a node is drawn as, `NodeWrapper`.
fn checked_node_type<'a, N: NodeData, E: EdgeData>(
    flow: &Flow<N, E>,
    node: &'a InternalNodeBase<N>,
) -> &'a str {
    // `node.type || 'default'`
    let name = node.r#type.as_deref().filter(|name| !name.is_empty());
    let Some(name) = name else {
        return "default";
    };
    let built_in = ["default", "input", "output", "group"].contains(&name);
    if built_in || flow.props.node_types.contains_key(name) {
        return name;
    }
    flow.draw_error("003", error_messages::error003(name));
    "default"
}

pub(crate) struct FlowCanvas<N: NodeData, E: EdgeData> {
    flow: Entity<Flow<N, E>>,
}

impl<N: NodeData, E: EdgeData> FlowCanvas<N, E> {
    pub(crate) fn new(flow: Entity<Flow<N, E>>) -> Self {
        Self { flow }
    }

    /// The element of a node, and whether a renderer of the app drew it. `measuring` leaves out
    /// the measured size.
    fn node_element(
        &self,
        id: &str,
        zoom: f32,
        measuring: bool,
        handles: &HandleCollector,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(AnyElement, bool)> {
        let flow = self.flow.read(cx);
        let node = flow.node_lookup.get(id)?;
        let node_type = checked_node_type(flow, node).to_string();
        let renderer = flow.props.node_types.get(&node_type).cloned();
        let measured = (!measuring).then(|| {
            let Rect { width, height, .. } = node_rect(node);
            Dimensions { width, height }
        });
        let width = measured.map(|size| size.width).or(node.width);
        let height = measured.map(|size| size.height).or(node.height);
        let props = NodeProps {
            id: id.to_string(),
            node: node.internals.user_node.clone(),
            selected: node.selected == Some(true),
            focused: matches!(&flow.focused, Some(Target::Node(focused)) if focused == id),
            dragging: node.dragging == Some(true),
            selectable: flow.is_node_selectable(node),
            draggable: flow.is_node_draggable(node),
            is_connectable: node.connectable.unwrap_or(flow.props.nodes_connectable),
            position_absolute: node.internals.position_absolute,
            z_index: node.internals.z,
            zoom,
            theme: flow.props.theme,
            flow: self.flow.clone(),
            measured,
            handles: handles.clone(),
        };
        let custom = renderer.is_some();
        let content = match renderer {
            Some(renderer) => renderer(props, window, cx),
            None => BuiltInNode::new(node_type, props).into_any_element(),
        };
        let scaled = |length: f64| px(length as f32 * zoom);
        let element = div()
            .id(SharedString::from(id.to_string()))
            .when_some(width, |this, width| this.w(scaled(width)))
            .when_some(height, |this, height| this.h(scaled(height)))
            .child(content)
            .into_any_element();
        Some((element, custom))
    }

    /// Lays out new and changed nodes at zoom 1 without painting them.
    /// Runs before the edges are looked at, so an unknown node type (003) is reported before an
    /// unknown edge type (011), in xyflow after it.
    fn measure_nodes(&self, window: &mut Window, cx: &mut App) {
        let mut updates = Vec::new();
        for id in self.flow.read(cx).nodes_to_measure() {
            let handles = HandleCollector::default();
            let Some((mut element, _)) = self.node_element(&id, 1.0, true, &handles, window, cx)
            else {
                continue;
            };
            // the error rolls back the hitboxes of the prepaint, which only runs to find the handles
            let Err(measured) = window.transact(|window| {
                let available = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                let size = element.layout_as_root(available, window, cx);
                element.prepaint_at(Point::default(), window, cx);
                Err::<(), _>(size)
            }) else {
                continue;
            };
            updates.push(InternalNodeUpdate {
                dimensions: Dimensions {
                    width: measured.width.as_f32().into(),
                    height: measured.height.as_f32().into(),
                },
                handle_bounds: handle_bounds(&handles.borrow().handles, Point::default(), 1.0),
                force: true,
                id,
            });
        }
        if !updates.is_empty() {
            self.flow
                .update(cx, |flow, cx| flow.apply_measurements(updates, cx));
        }
    }

    /// The drawn edges and then the nodes, each with its z index.
    fn visible_items(&self, cx: &App) -> Vec<(i64, RenderedItem, Option<Box<BaseEdge>>)> {
        let flow = self.flow.read(cx);
        let props = &flow.props;
        let Viewport { x, y, zoom } = flow.viewport();
        let transform = [x, y, zoom];
        let pane = flow.dimensions();
        let pane_rect = Rect {
            x: 0.0,
            y: 0.0,
            width: pane.width,
            height: pane.height,
        };
        let only_visible = props.only_render_visible_elements;
        let visible_nodes: Option<HashSet<&str>> = only_visible.then(|| {
            get_nodes_inside(&flow.node_lookup, pane_rect, transform, true, false)
                .into_iter()
                .map(|node| node.id.as_str())
                .collect()
        });
        let is_shown = |node: &InternalNodeBase<N>| node.hidden != Some(true);

        let default_hidden = flow.edge_default(|options| options.hidden);
        let default_z_index = flow.edge_default(|options| options.z_index);
        let edges = flow.edges().iter().filter_map(|edge| {
            let source = flow.node_lookup.get(&edge.source);
            let ends = source.zip(flow.node_lookup.get(&edge.target));
            let visible = |(source, target)| is_edge_visible(source, target, pane, transform);
            if only_visible && !ends.is_some_and(visible) {
                return None;
            }
            let drawn = ends.filter(|(source, target)| {
                edge.hidden.or(default_hidden) != Some(true) && is_shown(source) && is_shown(target)
            });
            let Some((source, target)) = drawn else {
                // an edge that is not drawn still has its errors
                flow.check_edge(&flow.resolve_edge(edge));
                return None;
            };
            let base = flow.base_edge(edge)?;
            let selected = edge.selected == Some(true);
            let z = get_elevated_edge_z_index(
                source,
                target,
                selected,
                edge.z_index.or(default_z_index).unwrap_or(0),
                props.elevate_edges_on_select,
                props.z_index_mode,
            );
            let item = RenderedItem::Edge {
                id: edge.id.clone(),
                path: base.path.clone(),
                interaction_width: flow.interaction_width(&base, edge),
                label: None,
            };
            // boxed, it is kilobytes with its styles and sorting would move it around
            Some((z, item, Some(Box::new(base))))
        });
        let nodes = flow.node_lookup.iter().filter_map(|(id, node)| {
            // `getNodesInside` leaves hidden nodes out, without it they are wrapped too
            if !only_visible && !is_shown(node) {
                checked_node_type(flow, node);
            }
            let visible = is_shown(node)
                && visible_nodes
                    .as_ref()
                    .is_none_or(|visible| visible.contains(id.as_str()));
            visible.then(|| {
                let item = RenderedItem::Node { id: id.clone() };
                (node.internals.z, item, None)
            })
        });
        edges.chain(nodes).collect()
    }

    fn layers(&self, window: &mut Window, cx: &mut App) -> Vec<(LayerPosition, AnyElement)> {
        let layers = self.flow.read(cx).props.layers.clone();
        let mut elements = Vec::with_capacity(layers.len());
        for (index, (position, render)) in layers.into_iter().enumerate() {
            let element = render(&self.flow, window, cx);
            let layer = div()
                .id(("layer", index))
                .relative()
                .size_full()
                .child(element)
                .into_any_element();
            elements.push((position, layer));
        }
        // the topmost layer has to insert its hitboxes last
        elements.sort_by_key(|(position, _)| *position as u8);
        elements
    }

    /// Prepaints an element with its center at a flow position and returns its size in flow units.
    fn prepaint_centered(
        &self,
        element: &mut AnyElement,
        at: XYPosition,
        rem_size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Dimensions {
        let flow = self.flow.read(cx);
        let zoom = flow.viewport().zoom;
        let center = flow.flow_to_screen_position(at);
        window.with_rem_size(Some(rem_size), |window| {
            let available = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
            let size = element.layout_as_root(available, window, cx);
            let origin = center - point(size.width / 2.0, size.height / 2.0);
            element.prepaint_at(origin, window, cx);
            Dimensions {
                width: f64::from(size.width.as_f32()) / zoom,
                height: f64::from(size.height.as_f32()) / zoom,
            }
        })
    }

    fn edge_line(&self, id: &str, base: BaseEdge, cx: &App) -> EdgeLine {
        let flow = self.flow.read(cx);
        let edge = flow.edge_lookup.get(id);
        let selected = edge.is_some_and(|edge| edge.selected == Some(true));
        let animated = edge
            .and_then(|edge| edge.animated)
            .or(flow.edge_default(|options| options.animated))
            == Some(true);
        let theme = &flow.props.theme;
        let updating = matches!(
            &flow.hovered,
            Some(Target::EdgeAnchor { edge_id, .. }) if edge_id == id
        );
        let focused = matches!(&flow.focused, Some(Target::Edge(focused)) if focused == id)
            && edge.is_some_and(|edge| flow.is_edge_selectable(&flow.resolve_edge(edge)));
        let color = if updating {
            theme.edge_updating
        } else if selected || focused {
            theme.edge_selected
        } else {
            theme.edge
        };
        let animated =
            animated.then(|| (cx.background_executor().now() - flow.started_at).as_secs_f64());
        EdgeLine::new(base, color, animated)
    }

    /// The text of an edge, and its bounds in flow coordinates.
    fn edge_text(
        &self,
        base: &BaseEdge,
        rem_size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(AnyElement, Rect)> {
        let text = base.label.as_ref()?;
        let flow = self.flow.read(cx);
        let mut element = text.render(&flow.props.theme, flow.viewport().zoom);
        let at = XYPosition::new(text.x, text.y);
        let size = self.prepaint_centered(&mut element, at, rem_size, window, cx);
        let bounds = Rect {
            x: at.x - size.width / 2.0,
            y: at.y - size.height / 2.0,
            width: size.width,
            height: size.height,
        };
        Some((element, bounds))
    }

    /// The `label_renderers` of an edge.
    fn edge_label_elements(
        &self,
        id: &str,
        base: &BaseEdge,
        rem_size: Pixels,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<AnyElement> {
        let labels = base.label_renderers.iter().enumerate();
        labels
            .map(|(index, label)| {
                let content =
                    window.with_rem_size(Some(rem_size), |window| (label.render)(window, cx));
                let mut element = div()
                    .id(SharedString::from(format!("edge-label-{id}-{index}")))
                    .child(content)
                    .into_any_element();
                let at = XYPosition::new(label.x, label.y);
                self.prepaint_centered(&mut element, at, rem_size, window, cx);
                element
            })
            .collect()
    }

    fn cursor(&self, cx: &App) -> CursorStyle {
        let flow = self.flow.read(cx);
        let cursors = &flow.props.cursors;
        match &flow.gesture {
            Gesture::Pan => return cursors.pane_dragging,
            Gesture::Drag(drag) if drag.started => return cursors.node_dragging,
            Gesture::Connect(_) => return cursors.connecting,
            Gesture::Select(_) => return cursors.selecting,
            _ => {}
        }
        match &flow.hovered {
            Some(Target::Handle(_)) => cursors.handle,
            Some(Target::NodesSelection) => cursors.nodes_selection,
            Some(Target::EdgeAnchor { .. }) => cursors.edge_anchor,
            Some(Target::Node(id)) => match flow.node_lookup.get(id) {
                Some(node) if flow.is_node_draggable(node) => cursors.node,
                Some(node) if flow.is_node_selectable(node) => cursors.selectable,
                _ => cursors.default,
            },
            Some(Target::Edge(id)) => match flow.edge_lookup.get(id) {
                Some(edge) if flow.is_edge_selectable(edge) => cursors.selectable,
                _ => cursors.default,
            },
            Some(Target::Pane) if flow.props.pan_zoom.pan_on_drag.allows(0) => cursors.pane,
            _ => cursors.default,
        }
    }

    fn listen(&self, hitboxes: &PaneHitboxes, window: &mut Window) {
        let (flow, pane) = (self.flow.clone(), hitboxes.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                flow.update(cx, |flow, cx| {
                    // a mouse press ends a finger whose end got lost
                    flow.on_touch_end(event.position, true, window, cx);
                    let Some((target, on_child)) = pointed_at(flow, event.position, &pane, window)
                    else {
                        return;
                    };
                    // a press focuses the node or edge it is on. What hides the pane also keeps the
                    // `track_focus` of the flow from the press. An input in the node has prevented
                    // the default before
                    flow.tab_from = None;
                    let hidden = !pane.pane.is_hovered(window);
                    let focus = flow
                        .focus_stop_at(&target)
                        .or_else(|| hidden.then(|| flow.focus_handle.clone()));
                    let prevented = window.default_prevented();
                    let on_pane = matches!(target, Target::Pane);
                    flow.on_mouse_down(event, target, on_child, false, cx);
                    // a selection box that starts on something is not a press on it: React Flow
                    // prevents the default, the focus stays where it is
                    if !on_pane && matches!(flow.gesture, Gesture::Select(_)) {
                        // but the flow only hears keys while it has the focus
                        if !prevented && !flow.has_focus(window) {
                            window.focus(&flow.focus_handle, cx);
                        }
                        window.prevent_default();
                    } else if let Some(focus) = focus
                        && !prevented
                    {
                        window.focus(&focus, cx);
                        window.prevent_default();
                    }
                });
            }
        });
        // moves and releases are captured, a gesture goes on outside of the pane
        let (flow, pane) = (self.flow.clone(), hitboxes.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                flow.update(cx, |flow, cx| {
                    // the browser reports enter and leave before the move
                    let pointed = pointed_at(flow, event.position, &pane, window);
                    // enter depends on the keys of this event
                    flow.sync_modifiers(event.modifiers);
                    flow.mouse_moves(pointed.map(|(target, _)| target), cx);
                    flow.pointer_moved(true, cx);
                    // a mouse beside a finger does not take part in its gesture
                    if flow.finger.is_none() {
                        flow.on_mouse_move(event, cx);
                    }
                });
            }
        });
        let (flow, pane) = (self.flow.clone(), hitboxes.clone());
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                flow.update(cx, |flow, cx| {
                    // a pan or a transition can have moved what the pointer is over
                    let pointed = pointed_at(flow, event.position, &pane, window);
                    let target = pointed.as_ref().map(|(target, _)| target.clone());
                    flow.update_hovered(target, true, cx);
                    let selecting = matches!(flow.gesture, Gesture::Select(_));
                    if flow.finger.is_none() {
                        flow.on_mouse_up(event, pointed, cx);
                    }
                    // nodes take the pointer again once the box is gone
                    if selecting {
                        let pointed = pointed_at(flow, event.position, &pane, window);
                        flow.update_hovered(pointed.map(|(target, _)| target), true, cx);
                    }
                });
            }
        });
        // gpui offers a finger when it goes down: claimed, it is no scroll, tap or long press
        let (flow, pane) = (self.flow.clone(), hitboxes.clone());
        window.on_mouse_event(move |event: &TouchDragEvent, phase, window, cx| {
            let position = event.position;
            flow.update(cx, |flow, cx| match event.phase {
                TouchPhase::Started => {
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    // gpui follows one finger: of an earlier one the end got lost, also when what
                    // is above the flow claims this one
                    flow.on_touch_end(position, true, window, cx);
                    if window.default_prevented() {
                        return;
                    }
                    // an element that keeps the pointer gets the taps and scrolls of gpui
                    if flow.takes_finger()
                        && let Some((target, false)) = pointed_at(flow, position, &pane, window)
                    {
                        window.prevent_default();
                        flow.on_touch_start(position, target, window.modifiers(), cx);
                    }
                }
                _ if phase != DispatchPhase::Capture => {}
                TouchPhase::Moved => flow.on_touch_move(position, window.modifiers(), window, cx),
                TouchPhase::Ended => flow.on_touch_end(position, false, window, cx),
                TouchPhase::Cancelled => flow.on_touch_end(position, true, window, cx),
            });
        });
        let hitbox = &hitboxes.pane;
        let (flow, pane) = (self.flow.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && pane.should_handle_scroll(window)
                && flow.update(cx, |flow, cx| flow.on_scroll(event, cx))
            {
                cx.stop_propagation();
            }
        });
        let (flow, pane) = (self.flow.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &PinchEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble
                && pane.should_handle_scroll(window)
                && flow.update(cx, |flow, cx| flow.on_pinch(event, cx))
            {
                cx.stop_propagation();
            }
        });
    }

    /// The boxes around selected nodes and while selecting, which are above all nodes.
    fn selection_boxes(&self, window: &mut Window, cx: &mut App) -> Vec<AnyElement> {
        let flow = self.flow.read(cx);
        let props = &flow.props;
        let (origin, viewport) = (flow.origin, flow.viewport());
        let nodes = flow.nodes_selection_bounds().map(|rect| Rect {
            x: rect.x * viewport.zoom + viewport.x,
            y: rect.y * viewport.zoom + viewport.y,
            width: rect.width * viewport.zoom,
            height: rect.height * viewport.zoom,
        });
        let selecting = flow.user_selection_rect();
        let boxes = [
            nodes.map(|rect| (rect, &props.nodes_selection_style)),
            selecting.map(|rect| (rect, &props.selection_style)),
        ];
        let boxes = boxes.into_iter().flatten().map(|(rect, style)| {
            let mut element = div()
                .bg(props.theme.selection)
                .border_1()
                .border_dashed()
                .border_color(props.theme.selection_border);
            element.style().refine(style);
            let element = element.w(px(rect.width as f32)).h(px(rect.height as f32));
            let origin = origin + point(px(rect.x as f32), px(rect.y as f32));
            (origin, element.into_any_element())
        });
        let boxes: Vec<_> = boxes.collect();
        let prepaint = |(origin, mut element): (_, AnyElement)| {
            let available = size(AvailableSpace::MinContent, AvailableSpace::MinContent);
            element.prepaint_as_root(origin, available, window, cx);
            element
        };
        boxes.into_iter().map(prepaint).collect()
    }
}

/// Hitboxes of the whole pane that block nothing, so what they are below can hide them.
#[derive(Clone)]
struct PaneHitboxes {
    pane: Hitbox,
    /// One below each drawn custom node, in the order of painting. The first one is above the
    /// layers and edge labels.
    below_nodes: Vec<(String, Hitbox)>,
    above_nodes: Hitbox,
}

/// What the pointer is over, and whether that is through an element of a node that keeps the
/// pointer with `.occlude()`. Such an element is a part of its node, as a `nodrag nopan nowheel` one
/// in the DOM. What lies over the nodes hides all hitboxes.
fn pointed_at<N: NodeData, E: EdgeData>(
    flow: &Flow<N, E>,
    position: Point<Pixels>,
    hitboxes: &PaneHitboxes,
    window: &Window,
) -> Option<(Target, bool)> {
    if !hitboxes.above_nodes.is_hovered(window) {
        return None;
    }
    let target = flow.target_at(flow.window_to_pane(position));
    if hitboxes.pane.is_hovered(window) {
        return Some((target, false));
    }
    // the element hides the hitboxes below its node
    let hidden = hitboxes
        .below_nodes
        .partition_point(|(_, hitbox)| !hitbox.is_hovered(window));
    let Some((owner, _)) = hidden
        .checked_sub(1)
        .and_then(|index| hitboxes.below_nodes.get(index))
    else {
        // hidden by what is below the nodes
        let on_node = matches!(
            target,
            Target::Node(_) | Target::Handle(_) | Target::NodesSelection
        );
        return on_node.then_some((target, false));
    };
    // what is painted above the node of the element wins, also over one that reaches out of it
    let painted = |target: &Target| {
        flow.rendered.iter().position(|item| match (item, target) {
            (RenderedItem::Node { id }, Target::Node(other)) => id == other,
            (RenderedItem::Node { id }, Target::Handle(handle)) => *id == handle.node_id,
            (RenderedItem::Edge { id, .. }, Target::Edge(other)) => id == other,
            (RenderedItem::Edge { id, .. }, Target::EdgeAnchor { edge_id, .. }) => id == edge_id,
            _ => false,
        })
    };
    let node = Target::Node(owner.clone());
    Some(match painted(&target).cmp(&painted(&node)) {
        _ if target == Target::NodesSelection => (target, false),
        Ordering::Greater => (target, false),
        Ordering::Equal => (target, true),
        Ordering::Less => (node, true),
    })
}

/// An edge with the defaults of the flow.
pub(crate) struct EdgeLine {
    base: BaseEdge,
    style: EdgeStyle,
    /// Seconds since the start of its animation.
    animated: Option<f64>,
}

impl EdgeLine {
    /// `color` is used if the edge has no own one.
    fn new(base: BaseEdge, color: Hsla, animated: Option<f64>) -> Self {
        let style = EdgeStyle {
            stroke: Some(base.color.unwrap_or(color)),
            stroke_width: Some(base.stroke_width),
            stroke_dasharray: base.stroke_dasharray.clone(),
            stroke_linecap: Some(base.stroke_linecap),
        };
        Self {
            base,
            style,
            animated,
        }
    }

    /// Paints the line and its markers. `origin` is the window position of the pane.
    fn paint(
        &self,
        markers: &Markers,
        origin: Point<Pixels>,
        viewport: Viewport,
        window: &mut Window,
        cx: &mut App,
    ) {
        let props = EdgePaintProps {
            path: &self.base.path.path,
            style: self.style.clone(),
            viewport,
            origin,
            animated: self.animated,
        };
        match &self.base.painter {
            Some(EdgePainter(paint)) => paint(&props, window, cx),
            None => props.paint_path(props.path, EdgeStyle::default(), window),
        }
        let color = self.style.stroke.unwrap_or(markers.theme.edge);
        for end in [PathEnd::Start, PathEnd::End] {
            paint_marker(&self.base, color, end, markers, origin, viewport, window);
        }
    }
}

/// Handles of a node that was laid out at `origin`, in flow units relative to the node.
fn handle_bounds(handles: &[RenderedHandle], origin: Point<Pixels>, zoom: f64) -> NodeHandleBounds {
    let of_type = |r#type| {
        let in_flow = |length: Pixels| f64::from(length.as_f32()) / zoom;
        handles
            .iter()
            .filter(|rendered| rendered.handle.r#type == r#type)
            .map(|rendered| HandleBounds {
                id: rendered.handle.id.clone(),
                node_id: rendered.handle.node_id.clone(),
                x: in_flow(rendered.bounds.origin.x - origin.x),
                y: in_flow(rendered.bounds.origin.y - origin.y),
                position: rendered.position,
                r#type,
                width: in_flow(rendered.bounds.size.width),
                height: in_flow(rendered.bounds.size.height),
            })
            .collect()
    };
    NodeHandleBounds {
        source: of_type(HandleType::Source),
        target: of_type(HandleType::Target),
    }
}

pub(crate) enum PaintItem {
    Edge {
        line: Box<EdgeLine>,
        label: Option<AnyElement>,
    },
    Node(AnyElement),
}

/// The line of the connection that is being dragged, with its label and `label_renderers`.
struct ConnectionLine {
    line: EdgeLine,
    labels: Vec<AnyElement>,
}

pub(crate) struct PrepaintState {
    hitboxes: PaneHitboxes,
    items: Vec<PaintItem>,
    /// Elements of the edges' `label_renderers`.
    edge_labels: Vec<AnyElement>,
    connection_line: Option<ConnectionLine>,
    selection_boxes: Vec<AnyElement>,
    layers: Vec<(LayerPosition, AnyElement)>,
    focus_stops: Vec<AnyElement>,
}

impl<N: NodeData, E: EdgeData> Element for FlowCanvas<N, E> {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Some(("gpui-flow", self.flow.entity_id()).into())
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let style = Style {
            size: Size {
                width: relative(1.0).into(),
                height: relative(1.0).into(),
            },
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> PrepaintState {
        let rem_size = window.rem_size();
        self.flow
            .update(cx, |flow, cx| flow.set_bounds(bounds, rem_size, cx));
        self.measure_nodes(window, cx);
        self.flow.update(cx, |flow, cx| flow.resolve_fit_view(cx));

        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            let mut layers = self.layers(window, cx);
            let prepaint_layer = |layer: &mut AnyElement, window: &mut Window, cx: &mut App| {
                let available = bounds.size.map(AvailableSpace::Definite);
                layer.prepaint_as_root(bounds.origin, available, window, cx);
            };
            for (position, layer) in &mut layers {
                if *position != LayerPosition::Foreground {
                    prepaint_layer(layer, window, cx);
                }
            }

            let viewport = self.flow.read(cx).viewport();
            let zoom = viewport.zoom as f32;
            let handles = HandleCollector::default();
            let mut rendered = Vec::new();
            let mut items = Vec::new();
            let mut visible_items = self.visible_items(cx);
            let stops = self.flow.update(cx, |flow, cx| {
                let drawn = visible_items.iter().map(|(_, item, _)| item);
                flow.sync_focus_stops(drawn, window, cx)
            });
            // from bottom to top; stable, so edges stay below nodes with the same z index
            visible_items.sort_by_key(|(z, ..)| *z);
            // before the nodes, which are above them
            let mut edge_labels = Vec::new();
            for (_, item, base) in &visible_items {
                let (RenderedItem::Edge { id, .. }, Some(base)) = (item, base) else {
                    continue;
                };
                let scaled_rem = rem_size * zoom;
                edge_labels.extend(self.edge_label_elements(id, base, scaled_rem, window, cx));
            }
            let mut below_nodes = Vec::new();
            let mut nodes = HashMap::new();
            let mut handles_moved = false;
            for (_, item, _) in &visible_items {
                let RenderedItem::Node { id } = item else {
                    continue;
                };
                let position = self.flow.read(cx).node_lookup.get(id);
                let position = position.map(|node| node.internals.position_absolute);
                let first_handle = handles.borrow().handles.len();
                let element = self.node_element(id, zoom, false, &handles, window, cx);
                let (Some(position), Some((mut element, custom))) = (position, element) else {
                    continue;
                };
                // Only a renderer of the app can put something into a node that hides the pane.
                // gpui goes through all hitboxes under the pointer in each `is_hovered`, so one of
                // the size of the pane per node makes a frame quadratic.
                if custom {
                    let below = window.insert_hitbox(bounds, HitboxBehavior::Normal);
                    below_nodes.push((id.clone(), below));
                }
                let origin = self.flow.read(cx).flow_to_screen_position(position);
                window.with_rem_size(Some(rem_size * zoom), |window| {
                    let available = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                    element.prepaint_as_root(origin, available, window, cx);
                });
                nodes.insert(id.clone(), element);
                // gpui rounds lengths to pixels, so handles are not exactly where they were at zoom 1
                let drawn = handle_bounds(
                    &handles.borrow().handles[first_handle..],
                    origin,
                    viewport.zoom,
                );
                self.flow.update(cx, |flow, _| {
                    // declared handles win, as in React Flow
                    let node = flow.node_lookup.get_mut(id);
                    let node = node.filter(|node| node.handles.is_none());
                    if let Some(bounds) =
                        node.and_then(|node| node.internals.handle_bounds.as_mut())
                        && *bounds != drawn
                    {
                        *bounds = drawn;
                        handles_moved = true;
                    }
                });
            }
            if handles_moved && !edge_labels.is_empty() {
                // these had to be placed before the nodes, to be below them
                let flow = self.flow.downgrade();
                window.on_next_frame(move |_, cx| {
                    flow.update(cx, |_, cx| cx.notify()).ok();
                });
            }
            let above_nodes = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            for (_, mut item, mut base) in visible_items {
                if handles_moved
                    && let RenderedItem::Edge {
                        id,
                        path,
                        interaction_width,
                        ..
                    } = &mut item
                {
                    let flow = self.flow.read(cx);
                    let edge = flow.edge_lookup.get(id);
                    base = edge.and_then(|edge| flow.base_edge(edge)).map(Box::new);
                    if let Some((base, edge)) = base.as_ref().zip(edge) {
                        *path = base.path.clone();
                        *interaction_width = flow.interaction_width(base, edge);
                    }
                }
                match (&mut item, base) {
                    (RenderedItem::Edge { id, label, .. }, Some(base)) => {
                        let text = self.edge_text(&base, rem_size * zoom, window, cx);
                        let has_background =
                            base.label.as_ref().is_some_and(|text| text.label_show_bg);
                        let (element, bounds) = text.unzip();
                        *label = bounds.filter(|_| has_background);
                        items.push(PaintItem::Edge {
                            line: Box::new(self.edge_line(id, *base, cx)),
                            label: element,
                        });
                    }
                    (RenderedItem::Node { id }, _) => match nodes.remove(id) {
                        Some(element) => items.push(PaintItem::Node(element)),
                        None => continue,
                    },
                    _ => {}
                }
                rendered.push(item);
            }
            let flow = self.flow.read(cx);
            let line_color = flow.props.theme.connection_line;
            let connection_line = flow.connection_line().map(|base| {
                let scaled_rem = rem_size * zoom;
                let text = self.edge_text(&base, scaled_rem, window, cx);
                let mut labels: Vec<_> = text.into_iter().map(|(element, _)| element).collect();
                labels.extend(self.edge_label_elements(
                    "connection",
                    &base,
                    scaled_rem,
                    window,
                    cx,
                ));
                ConnectionLine {
                    line: EdgeLine::new(base, line_color, None),
                    labels,
                }
            });
            let selection_boxes = self.selection_boxes(window, cx);
            // after the nodes, whose handles they tell
            let mut focus_stops = {
                let mut rects = HandleRects::new();
                if window.is_a11y_active() {
                    for drawn in &handles.borrow().handles {
                        let rect = (drawn.bounds.origin, drawn.bounds.bottom_right());
                        let node_id = drawn.handle.node_id.clone();
                        rects.entry(node_id).or_default().push(rect);
                    }
                }
                let flow = self.flow.read(cx);
                let mut stops = stops;
                flow.leave_out_far_stops(&mut stops, &rendered, window);
                flow.focus_elements(stops, rects, window)
            };
            for element in &mut focus_stops {
                let available = size(AvailableSpace::MinContent, AvailableSpace::MinContent);
                element.prepaint_as_root(bounds.origin, available, window, cx);
            }
            for (position, layer) in &mut layers {
                if *position == LayerPosition::Foreground {
                    prepaint_layer(layer, window, cx);
                }
            }
            self.flow.update(cx, |flow, cx| {
                flow.report_draw_errors(cx);
                flow.rendered = rendered;
                let RenderedHandles {
                    handles,
                    drag_handles,
                } = handles.take();
                flow.drag_handles = drag_handles;
                // nodes that are not visible keep the settings of their handles
                for RenderedHandle {
                    handle,
                    connectable,
                    callbacks,
                    ..
                } in handles
                {
                    if callbacks.is_valid_connection.is_none() && callbacks.on_connect.is_none() {
                        flow.handle_callbacks.remove(&handle);
                    } else {
                        flow.handle_callbacks.insert(handle.clone(), callbacks);
                    }
                    flow.connectable_handles.insert(handle, connectable);
                }
                flow.handle_callbacks
                    .retain(|handle, _| flow.node_lookup.contains_key(&handle.node_id));
                flow.connectable_handles
                    .retain(|handle, _| flow.node_lookup.contains_key(&handle.node_id));
            });
            PrepaintState {
                hitboxes: PaneHitboxes {
                    pane: hitbox,
                    below_nodes,
                    above_nodes,
                },
                items,
                edge_labels,
                connection_line,
                selection_boxes,
                layers,
                focus_stops,
            }
        })
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        state: &mut PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        let viewport = self.flow.read(cx).viewport();
        let rem_size = window.rem_size() * viewport.zoom as f32;
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            // events bubble from the last listener to the first, so elements in nodes come before us
            self.listen(&state.hitboxes, window);
            window.set_cursor_style(self.cursor(cx), &state.hitboxes.pane);

            let mut layers = std::mem::take(&mut state.layers);
            let mut paint_layers = |wanted, window: &mut Window, cx: &mut App| {
                for (position, layer) in &mut layers {
                    if *position == wanted {
                        layer.paint(window, cx);
                    }
                }
            };
            paint_layers(LayerPosition::Background, window, cx);
            for stop in &mut state.focus_stops {
                stop.paint(window, cx);
            }
            let props = &self.flow.read(cx).props;
            let markers = Markers::of(props);
            let mut edge_labels = std::mem::take(&mut state.edge_labels);
            let mut paint_labels = |window: &mut Window, cx: &mut App| {
                window.with_rem_size(Some(rem_size), |window| {
                    for label in &mut edge_labels {
                        label.paint(window, cx);
                    }
                });
                paint_layers(LayerPosition::EdgeLabels, window, cx);
            };
            let mut labels_painted = false;
            for item in &mut state.items {
                match item {
                    PaintItem::Edge { line, label } => {
                        line.paint(&markers, bounds.origin, viewport, window, cx);
                        if let Some(label) = label {
                            window.with_rem_size(Some(rem_size), |window| label.paint(window, cx));
                        }
                    }
                    PaintItem::Node(element) => {
                        if !std::mem::replace(&mut labels_painted, true) {
                            paint_labels(window, cx);
                        }
                        window.with_rem_size(Some(rem_size), |window| element.paint(window, cx));
                    }
                }
            }
            if !labels_painted {
                paint_labels(window, cx);
            }
            if let Some(ConnectionLine { line, labels }) = &mut state.connection_line {
                line.paint(&markers, bounds.origin, viewport, window, cx);
                window.with_rem_size(Some(rem_size), |window| {
                    for label in labels {
                        label.paint(window, cx);
                    }
                });
            }
            for element in &mut state.selection_boxes {
                element.paint(window, cx);
            }
            paint_layers(LayerPosition::Foreground, window, cx);
        });

        let flow = self.flow.downgrade();
        self.flow.update(cx, |this, _| {
            if this.needs_frame() {
                window.on_next_frame(move |_, cx| {
                    flow.update(cx, |flow, cx| flow.tick(cx)).ok();
                });
            } else {
                this.last_tick = None;
            }
        });
    }
}
