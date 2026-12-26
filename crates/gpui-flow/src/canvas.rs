//! The element that lays out and paints a [`ReactFlow`]: edges, nodes, layers and selection.

use std::{cell::RefCell, collections::HashSet, rc::Rc};

use gpui::{
    AnyElement, App, AvailableSpace, BorderStyle, Bounds, ContentMask, CursorStyle, DispatchPhase,
    Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId,
    IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent, Pixels, Point,
    ScrollEvent, SharedString, Size, Style, Window, div, point, prelude::*, px, quad, relative,
    size,
};
use gpui_flow_core::*;

use crate::{
    BaseEdge, EdgeData, EdgeProps, LayerPosition, NodeData, NodeProps, ReactFlow, Target,
    edges::{Dash, Stroke, built_in_type, paint_path},
    flow::RenderedItem,
    get_edge_path,
    handle::node_rect,
    interaction::Gesture,
    nodes::{HandleCollector, RenderedHandle, render_built_in},
};

/// `rem` at zoom 1, so that a length in rem is the same number of flow units in every app.
const REM: f32 = 16.0;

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
                window.with_rem_size(Some(px(REM)), |window| {
                    let available = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                    let size = element.layout_as_root(available, window, cx);
                    element.prepaint_at(Point::default(), window, cx);
                    Err::<(), _>(size)
                })
            }) else {
                continue;
            };
            updates.push(InternalNodeUpdate {
                dimensions: Dimensions {
                    width: measured.width.as_f32().into(),
                    height: measured.height.as_f32().into(),
                },
                handle_bounds: handle_bounds(&handles.borrow()),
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

        let edges = flow.edges().iter().filter_map(|edge| {
            let source = flow.node_lookup.get(&edge.source)?;
            let target = flow.node_lookup.get(&edge.target)?;
            if edge.hidden == Some(true)
                || !is_shown(source)
                || !is_shown(target)
                || (only_visible && !is_edge_visible(source, target, pane, transform))
            {
                return None;
            }
            let position = get_edge_position(GetEdgePositionParams {
                id: &edge.id,
                source_node: source,
                source_handle: edge.source_handle.as_deref(),
                target_node: target,
                target_handle: edge.target_handle.as_deref(),
                connection_mode: props.connection_mode,
                on_error: None,
            })?;
            let selected = edge.selected == Some(true);
            let z = get_elevated_edge_z_index(
                source,
                target,
                selected,
                edge.z_index.unwrap_or(0),
                props.elevate_edges_on_select,
                props.z_index_mode,
            );
            let edge_type = edge.r#type.as_deref().unwrap_or("default");
            let base = match props.edge_types.get(edge_type) {
                Some(renderer) => renderer(&EdgeProps {
                    edge: edge.clone(),
                    position,
                    selected,
                }),
                None => {
                    let line_type = built_in_type(edge_type).unwrap_or_default();
                    BaseEdge::new(get_edge_path(line_type, position))
                }
            };
            let item = RenderedItem::Edge {
                id: edge.id.clone(),
                path: base.path.clone(),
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

    fn edge_stroke(&self, id: &str, base: &BaseEdge, cx: &App) -> Stroke {
        let flow = self.flow.read(cx);
        let edge = flow.edge_lookup.get(id);
        let selected = edge.is_some_and(|edge| edge.selected == Some(true));
        let animated = edge.is_some_and(|edge| edge.animated == Some(true));
        let theme = &flow.props.theme;
        Stroke {
            color: base.color.unwrap_or(if selected {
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
            Some(Target::NodesSelection) => CursorStyle::OpenHand,
            Some(Target::Node(id)) => match flow.node_lookup.get(id) {
                Some(node) if flow.is_node_draggable(node) => CursorStyle::OpenHand,
                Some(node) if flow.is_node_selectable(node) => CursorStyle::PointingHand,
                _ => CursorStyle::Arrow,
            },
            Some(Target::Edge(id)) => match flow.edge_lookup.get(id) {
                Some(edge) if edge.selectable.unwrap_or(flow.props.elements_selectable) => {
                    CursorStyle::PointingHand
                }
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

/// Handles of a node that was laid out at the window origin with zoom 1.
fn handle_bounds(handles: &[RenderedHandle]) -> NodeHandleBounds {
    let of_type = |r#type| {
        handles
            .iter()
            .filter(|rendered| rendered.handle.r#type == r#type)
            .map(|rendered| HandleBounds {
                id: rendered.handle.id.clone(),
                node_id: rendered.handle.node_id.clone(),
                x: rendered.bounds.origin.x.as_f32().into(),
                y: rendered.bounds.origin.y.as_f32().into(),
                position: rendered.position,
                r#type,
                width: rendered.bounds.size.width.as_f32().into(),
                height: rendered.bounds.size.height.as_f32().into(),
            })
            .collect()
    };
    NodeHandleBounds {
        source: of_type(HandleType::Source),
        target: of_type(HandleType::Target),
    }
}

pub(crate) enum PaintItem {
    Edge(EdgePath, Stroke),
    Node(AnyElement),
}

pub(crate) struct PrepaintState {
    hitbox: Hitbox,
    items: Vec<PaintItem>,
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
        self.flow.update(cx, |flow, _| flow.set_bounds(bounds));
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
            let handles: HandleCollector = Rc::new(RefCell::new(Vec::new()));
            let mut rendered = Vec::new();
            let mut items = Vec::new();
            for (item, base) in self.visible_items(cx) {
                match (&item, base) {
                    (RenderedItem::Edge { id, .. }, Some(base)) => {
                        let stroke = self.edge_stroke(id, &base, cx);
                        items.push(PaintItem::Edge(base.path, stroke));
                    }
                    (RenderedItem::Node { id }, _) => {
                        let position = self.flow.read(cx).node_lookup.get(id);
                        let position = position.map(|node| node.internals.position_absolute);
                        let element = self.node_element(id, zoom, false, &handles, window, cx);
                        let (Some(position), Some(mut element)) = (position, element) else {
                            continue;
                        };
                        let origin = self.flow.read(cx).flow_to_screen_position(position);
                        window.with_rem_size(Some(px(REM * zoom)), |window| {
                            let available =
                                size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
                            element.prepaint_as_root(origin, available, window, cx);
                        });
                        items.push(PaintItem::Node(element));
                    }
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
                let drawn = handles.borrow();
                let drawn = drawn
                    .iter()
                    .map(|rendered| (rendered.handle.clone(), rendered.connectable));
                // nodes that are not visible keep the settings of their handles
                flow.connectable_handles.extend(drawn);
                flow.connectable_handles
                    .retain(|handle, _| flow.node_lookup.contains_key(&handle.node_id));
            });
            PrepaintState {
                hitbox,
                items,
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
        let rem_size = px(REM * viewport.zoom as f32);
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
            let mut labels_painted = false;
            for item in &mut state.items {
                match item {
                    PaintItem::Edge(path, stroke) => {
                        paint_path(&path.path, *stroke, bounds.origin, viewport, window);
                    }
                    PaintItem::Node(element) => {
                        if !std::mem::replace(&mut labels_painted, true) {
                            paint_layers(LayerPosition::EdgeLabels, window, cx);
                        }
                        window.with_rem_size(Some(rem_size), |window| element.paint(window, cx));
                    }
                }
            }
            if !labels_painted {
                paint_layers(LayerPosition::EdgeLabels, window, cx);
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
