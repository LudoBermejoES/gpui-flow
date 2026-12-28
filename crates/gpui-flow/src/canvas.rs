//! The element that lays out and paints a [`ReactFlow`]: edges, nodes, layers and selection.

use std::collections::{HashMap, HashSet};

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, CursorStyle, DispatchPhase,
    Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollEvent, SharedString, Size, Style, Window, div, point, prelude::*, px, quad, relative,
    rgb, size,
};
use gpui_flow_core::*;

use crate::{
    BaseEdge, EdgeData, LayerPosition, NodeData, NodeProps, ReactFlow, Target,
    edges::{Dash, PathEnd, Stroke, paint_marker, paint_path},
    flow::RenderedItem,
    get_edge_path,
    handle::node_rect,
    interaction::Gesture,
    nodes::{HandleCollector, RenderedHandle, RenderedHandles, render_built_in},
};

pub(crate) struct FlowCanvas<N: NodeData, E: EdgeData> {
    flow: Entity<ReactFlow<N, E>>,
}

impl<N: NodeData, E: EdgeData> FlowCanvas<N, E> {
    pub(crate) fn new(flow: Entity<ReactFlow<N, E>>) -> Self {
        Self { flow }
    }

    /// The element of a node. `measuring` leaves out the measured size.
    fn node_element(
        &self,
        id: &str,
        zoom: f32,
        measuring: bool,
        handles: &HandleCollector,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let flow = self.flow.read(cx);
        let node = flow.node_lookup.get(id)?;
        let node_type = node.r#type.as_deref().unwrap_or("default").to_string();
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
            dragging: node.dragging == Some(true),
            selectable: flow.is_node_selectable(node),
            draggable: flow.is_node_draggable(node),
            is_connectable: node.connectable.unwrap_or(flow.props.nodes_connectable),
            position_absolute: node.internals.position_absolute,
            z_index: node.internals.z,
            zoom,
            theme: flow.props.theme,
            measured,
            handles: handles.clone(),
        };
        let content = match renderer {
            Some(renderer) => renderer(props, window, cx),
            None => render_built_in(&node_type, props),
        };
        let scaled = |length: f64| px(length as f32 * zoom);
        Some(
            div()
                .id(SharedString::from(id.to_string()))
                .when_some(width, |this, width| this.w(scaled(width)))
                .when_some(height, |this, height| this.h(scaled(height)))
                .child(content)
                .into_any_element(),
        )
    }

    /// Lays out new and changed nodes at zoom 1 without painting them, `ResizeObserver` upstream.
    fn measure_nodes(&self, window: &mut Window, cx: &mut App) {
        let mut updates = Vec::new();
        for id in self.flow.read(cx).nodes_to_measure() {
            let handles = HandleCollector::default();
            let Some(mut element) = self.node_element(&id, 1.0, true, &handles, window, cx) else {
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

    /// Nodes and edges from bottom to top.
    fn visible_items(&self, cx: &App) -> Vec<(RenderedItem, Option<BaseEdge>)> {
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
            let source = flow.node_lookup.get(&edge.source)?;
            let target = flow.node_lookup.get(&edge.target)?;
            if edge.hidden.or(default_hidden) == Some(true)
                || !is_shown(source)
                || !is_shown(target)
                || (only_visible && !is_edge_visible(source, target, pane, transform))
            {
                return None;
            }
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
                label: None,
            };
            Some((z, item, Some(base)))
        });
        let nodes = flow.node_lookup.iter().filter_map(|(id, node)| {
            let visible = is_shown(node)
                && visible_nodes
                    .as_ref()
                    .is_none_or(|visible| visible.contains(id.as_str()));
            visible.then(|| {
                let item = RenderedItem::Node { id: id.clone() };
                (node.internals.z, item, None)
            })
        });
        let mut items: Vec<_> = edges.chain(nodes).collect();
        // stable, so edges stay below nodes with the same z index
        items.sort_by_key(|(z, ..)| *z);
        items
            .into_iter()
            .map(|(_, item, base)| (item, base))
            .collect()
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

    fn edge_stroke(&self, id: &str, base: &BaseEdge, cx: &App) -> Stroke {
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
        Stroke {
            color: base.color.unwrap_or(if updating {
                rgb(0x777777).into()
            } else if selected {
                theme.edge_selected
            } else {
                theme.edge
            }),
            width: base.stroke_width,
            // `stroke-dasharray: 5; animation: dashdraw 0.5s linear infinite`
            dash: animated.then(|| {
                let elapsed = cx.background_executor().now() - flow.started_at;
                Dash {
                    length: 5.0,
                    offset: 10.0 * (1.0 - (elapsed.as_secs_f64() / 0.5).fract()),
                }
            }),
        }
    }

    fn cursor(&self, cx: &App) -> CursorStyle {
        let flow = self.flow.read(cx);
        match &flow.gesture {
            Gesture::Pan => return CursorStyle::ClosedHand,
            Gesture::Drag(drag) if drag.started => return CursorStyle::ClosedHand,
            Gesture::Connect(_) => return CursorStyle::Crosshair,
            Gesture::Select(_) => return CursorStyle::PointingHand,
            _ => {}
        }
        match &flow.hovered {
            Some(Target::Handle(_)) => CursorStyle::Crosshair,
            // gpui has no move cursor
            Some(Target::NodesSelection | Target::EdgeAnchor { .. }) => CursorStyle::OpenHand,
            Some(Target::Node(id)) => match flow.node_lookup.get(id) {
                Some(node) if flow.is_node_draggable(node) => CursorStyle::OpenHand,
                Some(node) if flow.is_node_selectable(node) => CursorStyle::PointingHand,
                _ => CursorStyle::Arrow,
            },
            Some(Target::Edge(id)) => match flow.edge_lookup.get(id) {
                Some(edge) if flow.is_edge_selectable(edge) => CursorStyle::PointingHand,
                _ => CursorStyle::Arrow,
            },
            Some(Target::Pane) if flow.props.pan_zoom.pan_on_drag.allows(0) => {
                CursorStyle::OpenHand
            }
            _ => CursorStyle::Arrow,
        }
    }

    fn listen(&self, hitbox: &Hitbox, window: &mut Window) {
        let (flow, pane) = (self.flow.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && pane.is_hovered(window) {
                flow.update(cx, |flow, cx| flow.on_mouse_down(event, window, cx));
            }
        });
        // moves and releases are captured, a gesture goes on outside of the pane
        let (flow, pane) = (self.flow.clone(), hitbox.clone());
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture {
                let hovered = pane.is_hovered(window);
                flow.update(cx, |flow, cx| {
                    flow.on_mouse_move(event, window, cx);
                    let at = flow.window_to_pane(event.position);
                    let target = hovered.then(|| flow.target_at(at));
                    flow.update_hovered(target, cx);
                });
            }
        });
        let flow = self.flow.clone();
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Capture {
                flow.update(cx, |flow, cx| flow.on_mouse_up(event, cx));
            }
        });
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

    /// The connection line and the selection boxes, which are above all nodes.
    fn paint_overlays(&self, origin: Point<Pixels>, window: &mut Window, cx: &App) {
        let flow = self.flow.read(cx);
        let theme = &flow.props.theme;
        let viewport = flow.viewport();
        if let Some(connection) = flow.connection() {
            let position = EdgePosition {
                source_x: connection.from.x,
                source_y: connection.from.y,
                target_x: connection.to.x,
                target_y: connection.to.y,
                source_position: connection.from_position,
                target_position: connection.to_position,
            };
            let path = get_edge_path(flow.props.connection_line_type, position);
            let stroke = Stroke {
                color: theme.connection_line,
                width: 1.0,
                dash: None,
            };
            paint_path(&path.path, stroke, origin, viewport, window);
        }
        let mut paint_box = |rect: Rect| {
            let bounds = Bounds {
                origin: origin + point(px(rect.x as f32), px(rect.y as f32)),
                size: size(px(rect.width as f32), px(rect.height as f32)),
            };
            window.paint_quad(quad(
                bounds,
                px(0.0),
                theme.selection,
                px(1.0),
                theme.selection_border,
                BorderStyle::Dashed,
            ));
        };
        if let Some(rect) = flow.nodes_selection_bounds() {
            paint_box(Rect {
                x: rect.x * viewport.zoom + viewport.x,
                y: rect.y * viewport.zoom + viewport.y,
                width: rect.width * viewport.zoom,
                height: rect.height * viewport.zoom,
            });
        }
        if let Some(rect) = flow.user_selection_rect() {
            paint_box(rect);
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
        base: Box<BaseEdge>,
        stroke: Stroke,
        label: Option<AnyElement>,
    },
    Node(AnyElement),
}

pub(crate) struct PrepaintState {
    hitbox: Hitbox,
    items: Vec<PaintItem>,
    /// Elements of the edges' `label_renderers`.
    edge_labels: Vec<AnyElement>,
    layers: Vec<(LayerPosition, AnyElement)>,
}

impl<N: NodeData, E: EdgeData> Element for FlowCanvas<N, E> {
    type RequestLayoutState = ();
    type PrepaintState = PrepaintState;

    fn id(&self) -> Option<ElementId> {
        Some(("react-flow", self.flow.entity_id()).into())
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
            let visible_items = self.visible_items(cx);
            // before the nodes, which are above them
            let mut edge_labels = Vec::new();
            for (item, base) in &visible_items {
                let (RenderedItem::Edge { id, .. }, Some(base)) = (item, base) else {
                    continue;
                };
                for (index, label) in base.label_renderers.iter().enumerate() {
                    let content = window
                        .with_rem_size(Some(rem_size * zoom), |window| (label.render)(window, cx));
                    let mut element = div()
                        .id(SharedString::from(format!("edge-label-{id}-{index}")))
                        .child(content)
                        .into_any_element();
                    let at = XYPosition::new(label.x, label.y);
                    self.prepaint_centered(&mut element, at, rem_size * zoom, window, cx);
                    edge_labels.push(element);
                }
            }
            let mut nodes = HashMap::new();
            let mut handles_moved = false;
            for (item, _) in &visible_items {
                let RenderedItem::Node { id } = item else {
                    continue;
                };
                let position = self.flow.read(cx).node_lookup.get(id);
                let position = position.map(|node| node.internals.position_absolute);
                let first_handle = handles.borrow().handles.len();
                let element = self.node_element(id, zoom, false, &handles, window, cx);
                let (Some(position), Some(mut element)) = (position, element) else {
                    continue;
                };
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
                    let node = flow.node_lookup.get_mut(id);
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
            for (mut item, mut base) in visible_items {
                if handles_moved && let RenderedItem::Edge { id, path, .. } = &mut item {
                    let flow = self.flow.read(cx);
                    base = flow
                        .edge_lookup
                        .get(id)
                        .and_then(|edge| flow.base_edge(edge));
                    if let Some(base) = &base {
                        *path = base.path.clone();
                    }
                }
                match (&mut item, base) {
                    (RenderedItem::Edge { id, label, .. }, Some(base)) => {
                        let stroke = self.edge_stroke(id, &base, cx);
                        let element = base.label.as_ref().map(|text| {
                            let theme = self.flow.read(cx).props.theme;
                            let mut element = text.render(&theme, viewport.zoom);
                            let at = XYPosition::new(text.x, text.y);
                            let size = self.prepaint_centered(
                                &mut element,
                                at,
                                rem_size * zoom,
                                window,
                                cx,
                            );
                            *label = text.label_show_bg.then(|| Rect {
                                x: at.x - size.width / 2.0,
                                y: at.y - size.height / 2.0,
                                width: size.width,
                                height: size.height,
                            });
                            element
                        });
                        items.push(PaintItem::Edge {
                            base: Box::new(base),
                            stroke,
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
            for (position, layer) in &mut layers {
                if *position == LayerPosition::Foreground {
                    prepaint_layer(layer, window, cx);
                }
            }
            self.flow.update(cx, |flow, _| {
                flow.rendered = rendered;
                let RenderedHandles {
                    handles,
                    drag_handles,
                } = handles.take();
                flow.drag_handles = drag_handles;
                let drawn = handles
                    .into_iter()
                    .map(|rendered| (rendered.handle, rendered.connectable));
                // nodes that are not visible keep the settings of their handles
                flow.connectable_handles.extend(drawn);
                flow.connectable_handles
                    .retain(|handle, _| flow.node_lookup.contains_key(&handle.node_id));
            });
            PrepaintState {
                hitbox,
                items,
                edge_labels,
                layers,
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
            self.listen(&state.hitbox, window);
            window.set_cursor_style(self.cursor(cx), &state.hitbox);

            let mut layers = std::mem::take(&mut state.layers);
            let mut paint_layers = |wanted, window: &mut Window, cx: &mut App| {
                for (position, layer) in &mut layers {
                    if *position == wanted {
                        layer.paint(window, cx);
                    }
                }
            };
            paint_layers(LayerPosition::Background, window, cx);
            let (theme, default_marker_color) = {
                let props = &self.flow.read(cx).props;
                (props.theme, props.default_marker_color)
            };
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
                    PaintItem::Edge {
                        base,
                        stroke,
                        label,
                    } => {
                        paint_path(&base.path.path, *stroke, bounds.origin, viewport, window);
                        for end in [PathEnd::Start, PathEnd::End] {
                            paint_marker(
                                base,
                                end,
                                default_marker_color,
                                &theme,
                                bounds.origin,
                                viewport,
                                window,
                            );
                        }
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
            self.paint_overlays(bounds.origin, window, cx);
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
