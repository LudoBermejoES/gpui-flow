//! Pointer and keyboard handling of [`Flow`].
//!
//! Instead of listeners per element, one listener on the pane asks [`Flow::target_at`] what
//! is below the pointer. An element inside a node keeps a press for itself by stopping the event.
//! With `.occlude()` it only keeps it from dragging, panning and zooming, the click goes on.

use std::{cell::RefCell, collections::HashSet, sync::Arc, time::Duration};

use gpui::{
    Context, GestureTuning, InputEvent, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers,
    ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PinchEvent,
    Pixels, Point, ScrollDelta, ScrollEvent, ScrollSource, Task, Window, px,
};
use gpui_flow_core::*;
use web_time::Instant;

use crate::{
    DragContext, Edge, EdgeData, FinalConnectionState, Flow, FlowEvent, GestureState, HandleRef,
    Node, NodeData, NodeDrag, PanMove, PanOnDrag, Target, WheelAction, WheelUnit,
    flow::RenderedItem,
    get_closest_handle, get_handle,
    handle::{contains, handle_center, node_rect},
    handle_at, is_connection_valid, is_valid_handle,
    keys::{dom_key, is_symbol},
    nodes::{HandleCallbacks, OnHandleConnect},
    wheel_delta,
};

const FRAME: f64 = 1.0 / 60.0;
/// Long enough that it is not at once, short enough to be before the next frame.
const NEXT_TASK: Duration = Duration::from_millis(1);
/// How long after the last wheel event its move ends.
const WHEEL_IDLE: Duration = Duration::from_millis(150);

/// A press that turns into a click if it is released on the same element.
#[derive(Clone, Debug)]
pub(crate) struct Press<N> {
    target: Target,
    button: u8,
    /// Of a press on a node, in case it is deleted before the release: the node, and whether the
    /// click selects it.
    node: Option<(Arc<Node<N>>, bool)>,
    /// Where it was pressed, and the rectangle of `node` then, in flow coordinates.
    at: XYPosition,
    area: Rect,
}

/// The state of a connection that is being dragged.
pub(crate) struct ConnectionDrag<N, E> {
    /// As it was asked for, `from` may be another handle if this one has no id.
    handle: HandleRef,
    /// Of `handle`, as they were when it was pressed. A reconnection has none.
    callbacks: HandleCallbacks,
    from: HandleBounds,
    /// The edge that is being reconnected.
    reconnect: Option<Arc<Edge<E>>>,
    start: XYPosition,
    pointer: XYPosition,
    /// `to` of the last pointer move relative to the pane: a pan moves it over the flow without
    /// looking for a handle again.
    to: XYPosition,
    pub(crate) state: Option<ConnectionInProgress<N>>,
    /// Set while the pointer is at a valid handle.
    connection: Option<Connection>,
    /// Set by the first move of the pointer once the connection started.
    auto_panning: bool,
}

/// The selection rectangle.
pub(crate) struct UserSelection {
    /// In flow coordinates, so that it stays in place while auto panning.
    start: XYPosition,
    pointer: XYPosition,
    with_key: bool,
    pub(crate) in_progress: bool,
    /// As in [`ConnectionDrag`].
    auto_panning: bool,
}

/// The finger that the flow claimed. gpui reports no other one while it is down.
pub(crate) struct Finger {
    start: Point<Pixels>,
    down: Instant,
    target: Target,
    /// It left the touch slop: its gesture has the mouse down, and lifting it is no tap.
    pressed: bool,
}

/// The limits of d3-zoom for a double tap: `touchDelay` and `tapDistance`.
const D3_TAP_DELAY: Duration = Duration::from_millis(500);
const D3_TAP_DISTANCE: f64 = 10.0;

pub(crate) struct LastTap {
    down: Instant,
    start: Point<Pixels>,
    up: Instant,
    end: Point<Pixels>,
    on_pane: bool,
}

pub(crate) enum Gesture<N, E> {
    None,
    Pan,
    Drag(NodeDrag),
    Connect(Box<ConnectionDrag<N, E>>),
    Select(UserSelection),
}

impl<N, E> Gesture<N, E> {
    fn take(&mut self) -> Self {
        std::mem::replace(self, Self::None)
    }
}

fn keystroke_modifiers(keystroke: &Keystroke, window: &Window) -> Modifiers {
    let mut modifiers = keystroke.modifiers;
    // only there: the window keeps a Shift whose release got lost
    modifiers.shift |= is_symbol(&keystroke.key) && window.modifiers().shift;
    modifiers
}

/// Whether a finger left the touch slop. A browser holds the moves of a tap back from the gestures.
pub(crate) fn past_slop(start: Point<Pixels>, position: Point<Pixels>) -> bool {
    (position - start).magnitude() > f64::from(GestureTuning::default().touch_slop)
}

/// A connection that is at no handle. `to` is in flow, `pointer` in pane coordinates.
fn clear_target<N>(state: &mut ConnectionInProgress<N>, to: XYPosition, pointer: XYPosition) {
    state.is_valid = None;
    state.to = to;
    state.to_handle = None;
    state.to_position = state.from_position.opposite();
    state.to_node = None;
    state.pointer = pointer;
}

/// Runs what reports to an `on_error` and returns what it reported, by id and message.
fn collect_errors<R>(run: impl FnOnce(OnError) -> R) -> (R, Vec<(String, String)>) {
    let errors = RefCell::new(Vec::new());
    let result = run(&|id, message| {
        errors.borrow_mut().push((id.into(), message.into()));
    });
    (result, errors.into_inner())
}

fn button_number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 0,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
        MouseButton::Navigate(_) => 3,
    }
}

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    // --- what is below the pointer ---

    /// The topmost element at a position relative to the pane.
    pub fn target_at(&self, position: XYPosition) -> Target {
        let flow = self.pane_to_flow(position);
        if self
            .nodes_selection_bounds()
            .is_some_and(|bounds| contains(bounds, flow))
        {
            return Target::NodesSelection;
        }
        for item in self.rendered.iter().rev() {
            match item {
                RenderedItem::Node { id } => {
                    let Some(node) = self.node_lookup.get(id) else {
                        continue;
                    };
                    if let Some(handle) = handle_at(node, flow).map(HandleRef::from)
                        && self.is_connection_indicator(&handle)
                    {
                        return Target::Handle(handle);
                    }
                    if contains(node_rect(node), flow) {
                        return Target::Node(id.clone());
                    }
                }
                RenderedItem::Edge {
                    id,
                    path,
                    interaction_width,
                    label,
                } => {
                    let edge = self.edge_lookup.get(id);
                    if let Some(end) = edge.and_then(|edge| self.edge_anchor_at(edge, flow)) {
                        return Target::EdgeAnchor {
                            edge_id: id.clone(),
                            end,
                        };
                    }
                    let width = interaction_width.unwrap_or(20.0);
                    if label.is_some_and(|label| contains(label, flow))
                        || crate::edges::distance_to_path(path, flow) <= width / 2.0
                    {
                        return Target::Edge(id.clone());
                    }
                }
            }
        }
        Target::Pane
    }

    /// The end of an edge whose `EdgeAnchor` is at a flow position. The circle touches the handle.
    fn edge_anchor_at(&self, edge: &Edge<E>, at: XYPosition) -> Option<HandleType> {
        let radius = self.props.reconnect_radius;
        let mut anchors = self.edge_anchors(edge).into_iter().flatten();
        anchors
            .find(|(_, center)| (at.x - center.x).hypot(at.y - center.y) <= radius)
            .map(|(end, _)| end)
    }

    /// The centers of the `EdgeAnchor` circles of a reconnectable edge, the topmost first.
    pub(crate) fn edge_anchors(
        &self,
        edge: &Edge<E>,
    ) -> Option<impl Iterator<Item = (HandleType, XYPosition)> + use<N, E>> {
        let default = if self.props.edges_reconnectable {
            Reconnectable::Both
        } else {
            Reconnectable::Neither
        };
        let reconnectable = edge
            .reconnectable
            .or(self.edge_default(|options| options.reconnectable))
            .unwrap_or(default);
        if reconnectable == Reconnectable::Neither {
            return None;
        }
        let ends = self.edge_position(edge)?;
        let radius = self.props.reconnect_radius;
        // the target is painted last
        let anchors = [
            (
                HandleType::Target,
                ends.target_x,
                ends.target_y,
                ends.target_position,
            ),
            (
                HandleType::Source,
                ends.source_x,
                ends.source_y,
                ends.source_position,
            ),
        ];
        let anchors = anchors.into_iter().filter(move |&(end, ..)| {
            reconnectable == Reconnectable::Both || reconnectable == Reconnectable::Only(end)
        });
        Some(anchors.map(move |(end, x, y, position)| {
            let center = match position {
                Position::Left => XYPosition::new(x - radius, y),
                Position::Right => XYPosition::new(x + radius, y),
                Position::Top => XYPosition::new(x, y - radius),
                Position::Bottom => XYPosition::new(x, y + radius),
            };
            (end, center)
        }))
    }

    /// Whether a handle reacts to the pointer.
    fn is_connection_indicator(&self, handle: &HandleRef) -> bool {
        let flags = self
            .connectable_handles
            .get(handle)
            .copied()
            .unwrap_or_default();
        let connecting = self.connection().is_some() || self.connection_click_start.is_some();
        // the start of a click connection stays clickable, to end it
        let click_start = self.connection_click_start.as_ref() == Some(handle);
        flags.connectable
            && if connecting {
                flags.end || click_start
            } else {
                flags.start
            }
    }

    /// The handle at the position that a connection from `from` can see. The others let the
    /// pointer through to what is below them.
    fn handle_below(&self, position: XYPosition, from: &HandleRef) -> Option<HandleRef> {
        let hit = |handle: &HandleRef| {
            // `isPossibleEndHandle`
            let possible = match self.props.connection_mode {
                ConnectionMode::Strict => handle.r#type != from.r#type,
                ConnectionMode::Loose => handle.node_id != from.node_id || handle.id != from.id,
            };
            let flags = self.connectable_handles.get(handle);
            handle == from
                || (possible && flags.is_some_and(|flags| flags.connectable && flags.end))
        };
        let flow = self.pane_to_flow(position);
        self.rendered.iter().rev().find_map(|item| {
            let RenderedItem::Node { id } = item else {
                return None;
            };
            let node = self.node_lookup.get(id)?;
            let handle = handle_at(node, flow).map(HandleRef::from).filter(hit);
            // a node on top hides the handles below it
            (handle.is_some() || contains(node_rect(node), flow)).then_some(handle)
        })?
    }

    /// The box around the nodes that were selected with a selection rectangle, in flow coordinates.
    pub fn nodes_selection_bounds(&self) -> Option<Rect> {
        if !self.nodes_selection_active || self.user_selection_rect().is_some() {
            return None;
        }
        let rects = self
            .node_lookup
            .values()
            .filter(|node| node.selected == Some(true) && node.hidden != Some(true))
            .map(|node| {
                let Rect {
                    x,
                    y,
                    width,
                    height,
                } = node_rect(node);
                (x, y, x + width, y + height)
            });
        rects
            .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
            .map(|(x, y, x2, y2)| Rect {
                x,
                y,
                width: x2 - x,
                height: y2 - y,
            })
    }

    /// The connection that is being dragged.
    pub fn connection(&self) -> Option<&ConnectionInProgress<N>> {
        match &self.gesture {
            Gesture::Connect(drag) => drag.state.as_ref(),
            _ => None,
        }
    }

    /// What the pointer is over. Stays the same while a selection rectangle is drawn.
    pub fn hovered(&self) -> Option<&Target> {
        self.hovered.as_ref()
    }

    /// Id of the edge whose end is being dragged. The connection line replaces it.
    pub(crate) fn reconnecting_edge(&self) -> Option<&String> {
        match &self.gesture {
            Gesture::Connect(drag) if drag.state.is_some() => {
                drag.reconnect.as_ref().map(|edge| &edge.id)
            }
            _ => None,
        }
    }

    /// The selection rectangle in pane coordinates while the user draws it.
    pub fn user_selection_rect(&self) -> Option<Rect> {
        match &self.gesture {
            Gesture::Select(selection) if selection.in_progress => {
                Some(self.selection_rect(selection))
            }
            _ => None,
        }
    }

    fn selection_rect(&self, selection: &UserSelection) -> Rect {
        let Viewport { x, y, zoom } = self.viewport();
        let (start_x, start_y) = (selection.start.x * zoom + x, selection.start.y * zoom + y);
        let pointer = selection.pointer;
        Rect {
            x: pointer.x.min(start_x),
            y: pointer.y.min(start_y),
            width: (pointer.x - start_x).abs(),
            height: (pointer.y - start_y).abs(),
        }
    }

    pub(crate) fn is_node_draggable(&self, node: &InternalNodeBase<N>) -> bool {
        node.draggable.unwrap_or(self.props.nodes_draggable)
    }

    pub(crate) fn is_node_selectable(&self, node: &InternalNodeBase<N>) -> bool {
        node.selectable.unwrap_or(self.props.elements_selectable)
    }

    pub(crate) fn is_edge_selectable(&self, edge: &Edge<E>) -> bool {
        edge.selectable
            .or(self.edge_default(|options| options.selectable))
            .unwrap_or(self.props.elements_selectable)
    }

    /// Whether a node can be dragged by the element at a window position.
    fn is_drag_handle(&self, node: &InternalNodeBase<N>, position: Point<Pixels>) -> bool {
        node.drag_handle.as_ref().is_none_or(|name| {
            self.drag_handles.iter().any(|handle| {
                handle.node_id == node.id
                    && handle.name == *name
                    && handle.bounds.contains(&position)
            })
        })
    }

    fn gesture_state(&self) -> GestureState {
        GestureState {
            zoom_activation_key_pressed: self.keys.zoom_activation.is_pressed(),
            pan_activation_key_pressed: self.keys.pan_activation.is_pressed(),
            selection_key_pressed: self.keys.selection.is_pressed(),
            user_selection_active: matches!(self.gesture, Gesture::Select(_)),
            connection_in_progress: self.connection().is_some(),
        }
    }

    // --- mouse ---

    /// `on_child` is a press on an element of a node that keeps the pointer: it drags and pans
    /// nothing, the rest goes on to the node.
    pub(crate) fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        target: Target,
        on_child: bool,
        touch: bool,
        cx: &mut Context<Self>,
    ) {
        self.sync_modifiers(event.modifiers);
        // a second button does not interrupt a running gesture
        if !matches!(self.gesture, Gesture::None) {
            return;
        }
        let at = self.window_to_pane(event.position);
        let button = button_number(event.button);
        let node = match &target {
            Target::Node(id) | Target::Handle(HandleRef { node_id: id, .. }) => {
                self.node_lookup.get(id)
            }
            _ => None,
        };
        let area = node.map(|node| node_to_rect(node, self.props.node_origin));
        let node = node.map(|node| {
            let selects = self.click_selects(node);
            (node.internals.user_node.clone(), selects)
        });
        self.press = Some(Press {
            target: target.clone(),
            button,
            node,
            at: self.pane_to_flow(at),
            area: area.unwrap_or_default(),
        });
        let state = self.gesture_state();
        cx.notify();

        if button == 2 {
            self.context_menu(&target, cx);
        }
        if button == 0 {
            let pan_on_drag = &self.props.pan_zoom.pan_on_drag;
            // a finger pans with any list of buttons, so only nothing to pan reserves it
            let reserved = if touch {
                !pan_on_drag.is_enabled()
            } else {
                !pan_on_drag.allows(0)
            };
            let selects = self.props.elements_selectable
                && (state.selection_key_pressed
                    || (self.props.selection_on_drag
                        && target == Target::Pane
                        && !state.pan_activation_key_pressed
                        && reserved));
            if selects {
                self.gesture = Gesture::Select(UserSelection {
                    start: self.pane_to_flow(at),
                    pointer: at,
                    with_key: state.selection_key_pressed,
                    in_progress: false,
                    auto_panning: false,
                });
                return;
            }
        }

        let mut no_pan = target != Target::Pane;
        match target {
            Target::Handle(handle) if button == 0 => {
                self.start_connection(handle, None, at, cx);
                return;
            }
            Target::EdgeAnchor { edge_id, end } if button == 0 => {
                if let Some(edge) = self
                    .edge_lookup
                    .get(&edge_id)
                    .map(|edge| self.resolve_edge(edge))
                {
                    // the connection starts at the end that stays
                    let (node_id, id, r#type) = match end {
                        HandleType::Source => {
                            (&edge.target, &edge.target_handle, HandleType::Target)
                        }
                        HandleType::Target => {
                            (&edge.source, &edge.source_handle, HandleType::Source)
                        }
                    };
                    let handle = HandleRef {
                        node_id: node_id.clone(),
                        id: id.clone(),
                        r#type,
                    };
                    self.start_connection(handle, Some(edge), at, cx);
                }
                return;
            }
            Target::Node(id) => {
                let node = self.node_lookup.get(&id);
                let draggable = node.filter(|node| self.is_node_draggable(node));
                no_pan = on_child || draggable.is_some();
                let can_drag = !on_child
                    && draggable.is_some_and(|node| self.is_drag_handle(node, event.position));
                if can_drag && button == 0 {
                    self.start_drag(Some(id), at, cx);
                    return;
                }
            }
            Target::NodesSelection if button == 0 => {
                self.start_drag(None, at, cx);
                return;
            }
            _ => {}
        }

        let mut options = self.props.pan_zoom.clone();
        if touch && options.pan_on_drag.is_enabled() {
            options.pan_on_drag = PanOnDrag::Enabled(true);
        }
        if options.can_start_pan(state, no_pan, button, event.modifiers.control) {
            let transition = self.transition_viewport();
            self.pan_zoom.pan_start(at, button);
            self.end_interrupted(transition, cx);
            self.gesture = Gesture::Pan;
            if self.props.pan_zoom.pane_drag_threshold <= 0.0 {
                self.pan_zoom.start_move();
                let viewport = self.viewport_before_change(cx);
                cx.emit(FlowEvent::MoveStart(viewport));
            }
        }
    }

    fn context_menu(&mut self, target: &Target, cx: &mut Context<Self>) {
        // the menu takes the keyups
        self.keys.reset();
        match target {
            Target::Node(id) | Target::Handle(HandleRef { node_id: id, .. }) => {
                if let Some(node) = self.node_lookup.get(id) {
                    cx.emit(FlowEvent::NodeContextMenu(node.internals.user_node.clone()));
                }
            }
            Target::Edge(id) | Target::EdgeAnchor { edge_id: id, .. } => {
                if let Some(edge) = self.edge_lookup.get(id) {
                    cx.emit(FlowEvent::EdgeContextMenu(self.resolve_edge(edge)));
                }
            }
            Target::NodesSelection => {
                let selected = self.nodes().iter().filter(|n| n.selected == Some(true));
                let selected = selected.cloned().collect();
                cx.emit(FlowEvent::SelectionContextMenu(selected));
            }
            Target::Pane => {
                // when the right button pans, we only know on release if this was a click
                if !self.props.pan_zoom.pan_on_drag.allows(2) {
                    cx.emit(FlowEvent::PaneContextMenu);
                }
            }
        }
    }

    pub(crate) fn on_mouse_move(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        self.sync_modifiers(event.modifiers);
        let at = self.window_to_pane(event.position);
        if event.pressed_button.is_none() && !matches!(self.gesture, Gesture::None) {
            // the button was released where we could not see it
            self.press = None;
            self.finish_gesture(cx);
        }

        match self.gesture.take() {
            Gesture::None => return,
            Gesture::Pan => {
                self.gesture = Gesture::Pan;
                let before = self.viewport_before_change(cx);
                let threshold = self.props.pan_zoom.pane_drag_threshold;
                if let PanMove::Moved { started } = self.pan_zoom.pan_move(at, threshold) {
                    self.press = None;
                    if started {
                        cx.emit(FlowEvent::MoveStart(before));
                    }
                    // also at a `translate_extent`, where nothing moves
                    let viewport = self.report_viewport(before, cx);
                    cx.emit(FlowEvent::Move(viewport));
                }
            }
            Gesture::Drag(mut drag) => {
                drag.aborted |= drag.nodes_removed(&self.node_lookup);
                if drag.aborted {
                    self.press = None;
                    drag.auto_panning = false;
                    self.gesture = Gesture::Drag(drag);
                } else {
                    let threshold = self.props.node_drag_threshold;
                    // `mousePosition` of `XYDrag`: where the pointer last moved the nodes
                    let mouse = std::mem::replace(&mut drag.pointer, at);
                    let position = self.pane_to_flow(at);
                    let first = drag.started && !drag.auto_panning;
                    drag.auto_panning |= drag.started;
                    if !drag.started && drag.passes_threshold(at, threshold) {
                        self.begin_drag(&mut drag, cx);
                    }
                    drag.pointer = mouse;
                    // the first event after the start pans for the old pointer, and only then
                    // moves the nodes to where the new one was before the pan
                    let zoom = self.viewport().zoom;
                    let mut delta = XYPosition::default();
                    if first && self.props.auto_pan_on_node_drag {
                        let speed = self.props.auto_pan_speed;
                        delta = drag.auto_pan(self.dimensions(), speed, self.drag_context());
                    }
                    let panned = self.pan_by_pointer(delta, cx);
                    let grid = self.drag_context().snap_grid;
                    if drag.started && drag.leaves(position, grid) {
                        drag.pointer = at;
                        self.move_dragged_nodes(&mut drag, position, cx);
                    } else if panned && self.props.viewport.is_none() {
                        let position = drag.position_after_pan(delta, zoom);
                        self.move_dragged_nodes(&mut drag, position, cx);
                    }
                    self.gesture = Gesture::Drag(drag);
                }
            }
            Gesture::Connect(mut drag) => {
                drag.pointer = at;
                let threshold = self.props.connection_drag_threshold;
                let distance = (at.x - drag.start.x).hypot(at.y - drag.start.y);
                if drag.state.is_none() && distance > threshold {
                    self.begin_connection(&mut drag, cx);
                } else if drag.state.is_some() {
                    self.update_connection(&mut drag);
                }
                // without a state the node was deleted before the connection started
                if drag.state.is_some() || distance <= threshold {
                    let first = drag.state.is_some() && !drag.auto_panning;
                    drag.auto_panning |= first;
                    self.gesture = Gesture::Connect(drag);
                    // React Flow pans once in the event itself, then with every frame
                    if first {
                        self.auto_pan_frames(1.0, cx);
                    }
                }
            }
            Gesture::Select(mut selection) => {
                selection.pointer = at;
                let Rect { width, height, .. } = self.selection_rect(&selection);
                let threshold = if selection.with_key {
                    0.0
                } else {
                    self.props.pan_zoom.pane_drag_threshold
                };
                if !selection.in_progress && width.hypot(height) > threshold {
                    selection.in_progress = true;
                    self.press = None;
                    self.nodes_selection_active = false;
                    self.unselect_all(cx);
                    cx.emit(FlowEvent::SelectionStart);
                }
                let first = selection.in_progress && !selection.auto_panning;
                self.gesture = Gesture::Select(selection);
                // React Flow pans once in the first event, before it selects
                if first {
                    self.auto_pan_frames(1.0, cx);
                }
                if let Gesture::Select(mut selection) = self.gesture.take() {
                    if selection.in_progress {
                        selection.auto_panning = true;
                        self.update_user_selection(&selection, cx);
                    }
                    self.gesture = Gesture::Select(selection);
                }
            }
        }
        cx.notify();
    }

    /// Emits the enter and leave events, those of the pane only if `pane`.
    pub(crate) fn update_hovered(
        &mut self,
        target: Option<Target>,
        pane: bool,
        cx: &mut Context<Self>,
    ) {
        // the pane captures the pointer while it draws a selection
        if self.hovered == target || matches!(self.gesture, Gesture::Select(_)) {
            return;
        }
        let node_id = |target: &Option<Target>| match target {
            Some(Target::Node(id) | Target::Handle(HandleRef { node_id: id, .. })) => {
                Some(id.clone())
            }
            _ => None,
        };
        let edge_id = |target: &Option<Target>| match target {
            Some(Target::Edge(id) | Target::EdgeAnchor { edge_id: id, .. }) => Some(id.clone()),
            _ => None,
        };
        let previous = std::mem::replace(&mut self.hovered, target);
        let (old_node, new_node) = (node_id(&previous), node_id(&self.hovered));
        let (old_edge, new_edge) = (edge_id(&previous), edge_id(&self.hovered));
        let node = |id: &Option<String>| {
            let node = self.node_lookup.get(id.as_ref()?)?;
            Some(node.internals.user_node.clone())
        };
        let edge = |id: &Option<String>| {
            let edge = self.edge_lookup.get(id.as_ref()?)?;
            Some(self.resolve_edge(edge))
        };
        let (was_over, is_over) = (previous.is_some(), self.hovered.is_some());
        // the browser leaves the old element before it enters the new one, and reports the
        // pointer events of the pane before the mouse events of what is in it
        if pane && was_over && !is_over {
            cx.emit(FlowEvent::PaneMouseLeave);
        }
        if old_node != new_node
            && let Some(node) = node(&old_node)
        {
            cx.emit(FlowEvent::NodeMouseLeave(node));
        }
        if old_edge != new_edge
            && let Some(edge) = edge(&old_edge)
        {
            cx.emit(FlowEvent::EdgeMouseLeave(edge));
        }
        if pane && !was_over && is_over && !self.is_selecting() {
            cx.emit(FlowEvent::PaneMouseEnter);
        }
        if old_node != new_node
            && let Some(node) = node(&new_node)
        {
            cx.emit(FlowEvent::NodeMouseEnter(node));
        }
        if old_edge != new_edge
            && let Some(edge) = edge(&new_edge)
        {
            cx.emit(FlowEvent::EdgeMouseEnter(edge));
        }
        cx.notify();
    }

    /// A mouse that moves, before [`Self::update_hovered`]: after a finger it enters the pane
    /// again, or has nothing to leave.
    pub(crate) fn mouse_moves(&mut self, target: Option<Target>, cx: &mut Context<Self>) {
        let left = std::mem::take(&mut self.pane_left) && self.hovered.is_some();
        if left && target.is_some() && !self.is_selecting() {
            cx.emit(FlowEvent::PaneMouseEnter);
        }
        self.update_hovered(target, !left, cx);
    }

    /// Whether the pane is set up to draw a selection: `isSelecting` of React Flow.
    fn is_selecting(&self) -> bool {
        // the pan activation key pans with every button
        let drags = self.props.selection_on_drag
            && !self.keys.pan_activation.is_pressed()
            && !self.props.pan_zoom.pan_on_drag.allows(0);
        self.props.elements_selectable
            && (self.keys.selection.is_pressed()
                || matches!(self.gesture, Gesture::Select(_))
                || drags)
    }

    /// Emits the move events, after [`Self::update_hovered`] and before the gesture moves, that of
    /// the pane only if `pane`.
    pub(crate) fn pointer_moved(&mut self, pane: bool, cx: &mut Context<Self>) {
        let Some(target) = &self.hovered else {
            return;
        };
        if pane && !self.is_selecting() {
            cx.emit(FlowEvent::PaneMouseMove);
        }
        // d3 keeps the `mousemove` of a pan and of a node drag from the elements
        if matches!(
            self.gesture,
            Gesture::Pan | Gesture::Drag(_) | Gesture::Select(_)
        ) {
            return;
        }
        match target {
            Target::Node(id) | Target::Handle(HandleRef { node_id: id, .. }) => {
                if let Some(node) = self.node_lookup.get(id) {
                    cx.emit(FlowEvent::NodeMouseMove(node.internals.user_node.clone()));
                }
            }
            Target::Edge(id) | Target::EdgeAnchor { edge_id: id, .. } => {
                if let Some(edge) = self.edge_lookup.get(id) {
                    cx.emit(FlowEvent::EdgeMouseMove(self.resolve_edge(edge)));
                }
            }
            Target::Pane | Target::NodesSelection => {}
        }
    }

    /// `pointed` is what is below the pointer and `on_child`, `None` outside of the pane and on
    /// what covers it.
    pub(crate) fn on_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        pointed: Option<(Target, bool)>,
        cx: &mut Context<Self>,
    ) {
        self.sync_modifiers(event.modifiers);
        let button = button_number(event.button);
        let Some(press) = self.press.take_if(|press| press.button == button) else {
            // the press became a gesture; a different button does not end it
            let gesture_button = self.pan_zoom.pan_button().unwrap_or(0);
            if button == gesture_button {
                self.finish_gesture(cx);
            }
            return;
        };
        // the click goes to what holds both ends, which is above the pane
        if pointed.is_none() && button == 0 {
            self.finish_gesture(cx);
            return;
        }
        let at = self.window_to_pane(event.position);
        let XYPosition { x, y } = self.pane_to_flow(at);
        let Rect {
            x: left,
            y: top,
            width,
            height,
        } = press.area;
        let inside = (left..=left + width).contains(&x) && (top..=top + height).contains(&y);
        // a handle reaches out of its node
        let on_pressed = inside || press.at == (XYPosition { x, y });
        // deleted, but still drawn: the browser would click it
        let deleted = match &press.target {
            Target::Node(id) | Target::Handle(HandleRef { node_id: id, .. })
                if button == 0
                    && on_pressed
                    && !self.node_lookup.contains_key(id)
                    && self.rendered.iter().any(
                        |item| matches!(item, RenderedItem::Node { id: drawn } if drawn == id),
                    ) =>
            {
                press.node
            }
            _ => None,
        };
        let on_child = pointed.as_ref().is_some_and(|(_, on_child)| *on_child);
        let released = pointed.map_or_else(|| self.target_at(at), |(target, _)| target);
        // a connection does not take the click: down and up on one node click that node
        let connected = matches!(&self.gesture, Gesture::Connect(drag) if drag.state.is_some());
        let node_of = |target: &Target| match target {
            Target::Handle(handle) => Some(handle.node_id.clone()),
            Target::Node(id) => Some(id.clone()),
            _ => None,
        };
        let pressed = node_of(&press.target);
        let same_node = pressed.is_some() && pressed == node_of(&released);
        // d3-drag also suppresses the click when the pointer left the node without moving it
        let left_drag = deleted.is_none()
            && matches!(self.gesture, Gesture::Drag(_))
            && released != press.target
            && !same_node;
        if (self.finish_gesture(cx) && !(connected && same_node)) || left_drag {
            return;
        }
        // `onSelectNodeHandler`: `handleNodeClick` misses the node, `onClick` runs anyway
        if let Some((node, selects)) = deleted {
            // the handle's `onClick` runs first
            if let Target::Handle(handle) = press.target
                && self.props.connect_on_click
            {
                self.click_handle(handle, cx);
            }
            if selects {
                self.report_error("012", error_messages::error012(&node.id), cx);
            }
            cx.emit(FlowEvent::NodeClick(node));
            return;
        }
        if released != press.target && !same_node {
            // the browser clicks what holds both ends, which is the pane if one end is on it
            if button == 0 && (released == Target::Pane || press.target == Target::Pane) {
                self.click_pane(cx);
            }
            return;
        }
        // the browser clicks what holds both ends: the node, if one end is on its handle
        let released = match pressed {
            Some(node_id) if released != press.target => Target::Node(node_id),
            _ => released,
        };
        if button == 2 && press.target == Target::Pane {
            if self.props.pan_zoom.pan_on_drag.allows(2) {
                cx.emit(FlowEvent::PaneContextMenu);
            }
        } else if button == 0 {
            self.click(released, at, connected, on_child, event, cx);
        }
    }

    // --- touch ---

    /// Whether a finger that goes down now can be claimed.
    pub(crate) fn takes_finger(&self) -> bool {
        self.finger.is_none() && matches!(self.gesture, Gesture::None)
    }

    pub(crate) fn on_touch_start(
        &mut self,
        position: Point<Pixels>,
        target: Target,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.sync_modifiers(modifiers);
        if !self.is_selecting() {
            cx.emit(FlowEvent::PaneMouseEnter);
        }
        self.finger = Some(Finger {
            start: position,
            down: cx.background_executor().now(),
            target,
            pressed: false,
        });
        cx.notify();
    }

    pub(crate) fn on_touch_move(
        &mut self,
        position: Point<Pixels>,
        modifiers: Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(finger) = &mut self.finger else {
            return;
        };
        let pressed = finger.pressed;
        finger.pressed |= past_slop(finger.start, position);
        let (moves, start, target) = (finger.pressed, finger.start, finger.target.clone());
        self.sync_modifiers(modifiers);
        if !self.is_selecting() {
            cx.emit(FlowEvent::PaneMouseMove);
        }
        if !moves {
            return;
        }
        if !pressed {
            // React Flow reconnects on mouse down only, which a finger that moves does not send
            let target = match target {
                Target::EdgeAnchor { edge_id, .. } => Target::Edge(edge_id),
                target => target,
            };
            let down = MouseDownEvent {
                position: start,
                modifiers,
                ..MouseDownEvent::default()
            };
            self.on_mouse_down(&down, target, false, true, cx);
            // no mouse press gave the flow the focus, without which it hears no keys
            if !self.has_focus(window) {
                window.focus(&self.focus_handle, cx);
            }
        }
        let event = MouseMoveEvent {
            position,
            modifiers,
            pressed_button: Some(MouseButton::Left),
        };
        self.on_mouse_move(&event, cx);
    }

    /// A finger that was lifted, or `cancelled` by the system.
    pub(crate) fn on_touch_end(
        &mut self,
        position: Point<Pixels>,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(finger) = self.finger.take() else {
            return;
        };
        // the pane captures the pointer of a selection: it is released before it leaves
        let selecting = matches!(self.gesture, Gesture::Select(_));
        if !selecting {
            cx.emit(FlowEvent::PaneMouseLeave);
        }
        // without a mouse over the flow, what a tap hovers next is left already
        self.pane_left |= self.hovered.is_none();
        if finger.pressed {
            if cancelled && let Gesture::Connect(drag) = &self.gesture {
                let pointer = drag.pointer;
                let to = self.pane_to_flow(pointer);
                if let Gesture::Connect(drag) = &mut self.gesture {
                    drag.connection = None;
                    if let Some(state) = &mut drag.state {
                        clear_target(state, to, pointer);
                    }
                }
            }
            self.press = None;
            self.finish_gesture(cx);
        }
        if selecting {
            cx.emit(FlowEvent::PaneMouseLeave);
        }
        if !cancelled && !finger.pressed {
            self.tap(position, finger, window, cx);
        }
        cx.notify();
    }

    /// What a browser does with a tap: the mouse events, or the double tap of d3-zoom.
    fn tap(
        &mut self,
        position: Point<Pixels>,
        finger: Finger,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tuning = GestureTuning::default();
        let now = cx.background_executor().now();
        let Finger {
            start,
            down,
            target,
            ..
        } = finger;
        let on_pane = target == Target::Pane;
        let last = self.last_tap.take();
        // what the browser counts as a double click
        let again = last.as_ref().is_some_and(|last| {
            now - last.up <= tuning.multi_tap_interval
                && (position - last.end).magnitude() <= f64::from(tuning.multi_tap_slop)
        });
        // what d3-zoom counts as one, on the pane only
        let d3_again = last.is_some_and(|last| {
            on_pane
                && last.on_pane
                && down - last.down < D3_TAP_DELAY
                && (position - last.start).magnitude() < D3_TAP_DISTANCE
        });
        if !again && !d3_again {
            self.last_tap = Some(LastTap {
                down,
                start,
                up: now,
                end: position,
                on_pane,
            });
        }
        let modifiers = window.modifiers();
        let options = &self.props.pan_zoom;
        // d3-zoom takes the touch events of a pane it can pan, and with them the click
        if d3_again
            && options.zoom_on_double_click
            && options.pan_on_drag.is_enabled()
            && !self.keys.selection.is_pressed()
        {
            let at = self.window_to_pane(position);
            self.double_click_zoom(at, modifiers, cx);
            return;
        }
        // a pane that draws boxes with the mouse hears clicks from them only, and React Flow draws
        // none for a finger that could pan
        let no_click = target == Target::Pane
            && self.is_selecting()
            && !self.keys.selection.is_pressed()
            && self.props.pan_zoom.pan_on_drag.is_enabled();
        self.update_hovered(Some(target), false, cx);
        self.pointer_moved(false, cx);
        if no_click {
            window.focus(&self.focus_handle, cx);
            return;
        }
        let click_count = if again { 2 } else { 1 };
        // as real events, so that the elements of the app get the click too
        window.defer(cx, move |window, cx| {
            let down = MouseDownEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count,
                first_mouse: false,
            };
            window.dispatch_event(down.to_platform_input(), cx);
            let up = MouseUpEvent {
                button: MouseButton::Left,
                position,
                modifiers,
                click_count,
            };
            window.dispatch_event(up.to_platform_input(), cx);
        });
    }

    /// Ends the running gesture. Returns true if it moved something, so there is no click.
    fn finish_gesture(&mut self, cx: &mut Context<Self>) -> bool {
        cx.notify();
        match self.gesture.take() {
            Gesture::None => false,
            Gesture::Pan => {
                let Some(end) = self.pan_zoom.pan_end() else {
                    return false;
                };
                if end.dragged {
                    // without a move, the click comes first
                    if end.moved {
                        self.end_move(cx);
                    } else {
                        let this = cx.entity();
                        cx.defer(move |cx| this.update(cx, |this, cx| this.end_move(cx)));
                    }
                }
                end.moved
            }
            Gesture::Drag(drag) => {
                if !drag.started || drag.items.is_empty() {
                    return false;
                }
                if drag.aborted || drag.nodes_removed(&self.node_lookup) {
                    self.update_node_positions(&drag.items, false, cx);
                    return drag.moved;
                }
                let event = drag.event_nodes(&self.node_lookup, false);
                if drag.moved {
                    self.update_node_positions(&drag.items, false, cx);
                }
                if let Some((node, nodes)) = event {
                    let selection = drag.node_id.is_none().then(|| nodes.clone());
                    cx.emit(FlowEvent::NodeDragStop { node, nodes });
                    if let Some(nodes) = selection {
                        cx.emit(FlowEvent::SelectionDragStop(nodes));
                    }
                }
                drag.moved
            }
            Gesture::Connect(drag) => {
                let Some(state) = drag.state else {
                    return false;
                };
                if let Some(connection) = drag.connection {
                    match drag.reconnect.clone() {
                        Some(edge) => cx.emit(FlowEvent::Reconnect { edge, connection }),
                        None => self.connect(connection, drag.callbacks.on_connect, cx),
                    }
                }
                let state = FinalConnectionState {
                    is_valid: state.is_valid,
                    from: state.from,
                    from_handle: (&state.from_handle).into(),
                    from_position: state.from_position,
                    from_node: state.from_node,
                    to: state.to,
                    to_position: state.to_handle.as_ref().map(|_| state.to_position),
                    to_handle: state.to_handle,
                    to_node: state.to_node,
                    pointer: state.pointer,
                };
                cx.emit(FlowEvent::ConnectEnd(state.clone()));
                if let Some(edge) = drag.reconnect {
                    cx.emit(FlowEvent::ReconnectEnd {
                        edge,
                        handle_type: drag.handle.r#type,
                        state,
                    });
                }
                true
            }
            Gesture::Select(selection) => {
                if selection.in_progress {
                    self.nodes_selection_active = !self.box_selection.0.is_empty();
                    self.focus_selection = self.nodes_selection_active;
                    cx.emit(FlowEvent::SelectionEnd);
                }
                selection.in_progress
            }
        }
    }

    fn click(
        &mut self,
        target: Target,
        at: XYPosition,
        after_connecting: bool,
        on_child: bool,
        event: &MouseUpEvent,
        cx: &mut Context<Self>,
    ) {
        let double = event.click_count == 2;
        // a handle has the `nopan` class, which keeps d3-zoom from a double click
        let on_handle = matches!(target, Target::Handle(_));
        let node_id = match target {
            Target::Handle(handle) => {
                let node_id = handle.node_id.clone();
                // the click that ends a connection does not start a click connection
                if self.props.connect_on_click && !after_connecting {
                    self.click_handle(handle, cx);
                }
                node_id
            }
            Target::Node(id) => id,
            Target::Edge(id) | Target::EdgeAnchor { edge_id: id, .. } => {
                self.click_edge(&id, double, cx);
                return;
            }
            Target::Pane => {
                self.click_pane(cx);
                if double {
                    self.double_click_zoom(at, event.modifiers, cx);
                }
                return;
            }
            Target::NodesSelection => return,
        };

        let Some(node) = self.node_lookup.get(&node_id) else {
            return;
        };
        let user_node = node.internals.user_node.clone();
        if self.click_selects(node) {
            self.click_select_node(&node_id, cx);
        }
        cx.emit(FlowEvent::NodeClick(user_node.clone()));
        // only a draggable node keeps d3-zoom from the double click, and d3 stops it there
        if double {
            let draggable = self.node_lookup.get(&node_id);
            if on_handle
                || on_child
                || draggable.is_some_and(|node| self.is_node_draggable(node))
                || !self.double_click_zoom(at, event.modifiers, cx)
            {
                cx.emit(FlowEvent::NodeDoubleClick(user_node));
            }
        }
    }

    fn double_click_zoom(
        &mut self,
        at: XYPosition,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.props.pan_zoom.zoom_on_double_click || modifiers.control {
            return false;
        }
        let before = self.viewport_before_change(cx);
        cx.emit(FlowEvent::MoveStart(before));
        self.pan_zoom.double_click_zoom(at, modifiers.shift);
        true
    }

    /// Otherwise the node cannot be selected, or was when its drag started.
    fn click_selects(&self, node: &InternalNodeBase<N>) -> bool {
        self.is_node_selectable(node)
            && (!self.props.select_nodes_on_drag
                || !self.is_node_draggable(node)
                || self.props.node_drag_threshold > 0.0)
    }

    /// `handleNodeClick`. Returns whether it unselected the node, which also blurs it.
    pub(crate) fn select_clicked_node(
        &mut self,
        id: &str,
        unselect: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.nodes_selection_active = false;
        let selected = self
            .node_lookup
            .get(id)
            .is_some_and(|node| node.selected == Some(true));
        if !selected {
            self.add_selected_nodes(&[id], cx);
        } else if unselect || self.multi_selection_active() {
            self.unselect_node(id, cx);
            return true;
        }
        false
    }

    fn click_select_node(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.select_clicked_node(id, false, cx) {
            self.blur = Some(Target::Node(id.into()));
        }
    }

    fn click_edge(&mut self, id: &str, double: bool, cx: &mut Context<Self>) {
        let Some(edge) = self.edge_lookup.get(id) else {
            self.report_error("016", error_messages::error016(id), cx);
            return;
        };
        let edge = self.resolve_edge(edge);
        if self.is_edge_selectable(&edge) {
            self.nodes_selection_active = false;
            if edge.selected == Some(true) && self.multi_selection_active() {
                self.unselect_edge(id, cx);
                self.blur = Some(Target::Edge(id.into()));
            } else {
                self.add_selected_edges(&[id], cx);
            }
        }
        cx.emit(FlowEvent::EdgeClick(edge.clone()));
        if double {
            cx.emit(FlowEvent::EdgeDoubleClick(edge));
        }
    }

    fn click_pane(&mut self, cx: &mut Context<Self>) {
        if self.connection_click_start.take().is_some() {
            cx.emit(FlowEvent::ClickConnectEnd(None));
        }
        cx.emit(FlowEvent::PaneClick);
        self.nodes_selection_active = false;
        if self.props.elements_selectable {
            self.unselect_all(cx);
        }
    }

    // --- dragging nodes ---

    fn drag_context(&self) -> DragContext<'_, N> {
        DragContext {
            node_lookup: &self.node_lookup,
            node_extent: self.props.node_extent,
            node_origin: self.props.node_origin,
            snap_grid: self.props.snap_to_grid.then_some(self.props.snap_grid),
            nodes_draggable: self.props.nodes_draggable,
            on_error: None,
        }
    }

    fn start_drag(&mut self, node_id: Option<String>, at: XYPosition, cx: &mut Context<Self>) {
        let mut drag = NodeDrag::new(node_id, at);
        if self.props.node_drag_threshold == 0.0 {
            self.begin_drag(&mut drag, cx);
        }
        self.gesture = Gesture::Drag(drag);
    }

    /// `startDrag`
    fn begin_drag(&mut self, drag: &mut NodeDrag, cx: &mut Context<Self>) {
        let multi = self.multi_selection_active();
        if let Some(id) = drag.node_id.clone()
            && let Some(node) = self.node_lookup.get(&id)
        {
            let select = self.is_node_selectable(node) && self.props.select_nodes_on_drag;
            let selected = node.selected == Some(true);
            if select {
                self.click_select_node(&id, cx);
            } else if !multi && !selected {
                self.unselect_all(cx);
            }
        }
        let position = self.pane_to_flow(drag.pointer);
        drag.start(position, multi, self.drag_context());
        if let Some((node, nodes)) = drag.event_nodes(&self.node_lookup, true) {
            let selection = drag.node_id.is_none().then(|| nodes.clone());
            cx.emit(FlowEvent::NodeDragStart { node, nodes });
            if let Some(nodes) = selection {
                cx.emit(FlowEvent::SelectionDragStart(nodes));
            }
        }
    }

    fn move_dragged_nodes(
        &mut self,
        drag: &mut NodeDrag,
        position: XYPosition,
        cx: &mut Context<Self>,
    ) {
        let (moved, errors) = collect_errors(|on_error| {
            let context = DragContext {
                on_error: Some(on_error),
                ..self.drag_context()
            };
            drag.update(position, context)
        });
        self.report_errors(errors, cx);
        if !moved {
            return;
        }
        self.update_node_positions(&drag.items, true, cx);
        if let Some((node, nodes)) = drag.event_nodes(&self.node_lookup, true) {
            let selection = drag.node_id.is_none().then(|| nodes.clone());
            cx.emit(FlowEvent::NodeDrag { node, nodes });
            if let Some(nodes) = selection {
                cx.emit(FlowEvent::SelectionDrag(nodes));
            }
        }
    }

    // --- connecting ---

    fn start_connection(
        &mut self,
        handle: HandleRef,
        reconnect: Option<Arc<Edge<E>>>,
        at: XYPosition,
        cx: &mut Context<Self>,
    ) {
        let from = get_handle(
            &handle.node_id,
            handle.r#type,
            handle.id.as_deref(),
            &self.node_lookup,
            self.props.connection_mode,
            false,
        );
        let Some(from) = from else {
            return;
        };
        let callbacks = reconnect
            .is_none()
            .then(|| self.handle_callbacks.get(&handle).cloned())
            .flatten()
            .unwrap_or_default();
        let mut drag = Box::new(ConnectionDrag {
            from: HandleBounds {
                r#type: handle.r#type,
                ..from
            },
            handle,
            callbacks,
            reconnect,
            start: at,
            pointer: at,
            to: at,
            state: None,
            connection: None,
            auto_panning: false,
        });
        if self.props.connection_drag_threshold == 0.0 {
            self.begin_connection(&mut drag, cx);
            // nothing is looked for before the pointer moves
            drag.connection = None;
            let pointer = self.pane_to_flow(at);
            if let Some(state) = &mut drag.state {
                clear_target(state, pointer, at);
                drag.to = at;
            }
        }
        self.gesture = Gesture::Connect(drag);
    }

    fn begin_connection(&mut self, drag: &mut ConnectionDrag<N, E>, cx: &mut Context<Self>) {
        self.update_connection(drag);
        if drag.state.is_none() {
            return;
        }
        if let Some(edge) = drag.reconnect.clone() {
            cx.emit(FlowEvent::ReconnectStart {
                edge,
                handle_type: drag.handle.r#type,
            });
        }
        cx.emit(FlowEvent::ConnectStart(drag.handle.clone()));
    }

    fn validate_connection(
        &self,
        to: &HandleRef,
        from: &HandleRef,
        callbacks: &HandleCallbacks,
    ) -> crate::HandleValidation {
        is_valid_handle(
            to,
            from,
            self.props.connection_mode,
            &self.connectable_handles,
            |connection| {
                let of_handle = callbacks.is_valid_connection.as_ref();
                let is_valid = of_handle.or(self.props.is_valid_connection.as_ref());
                is_valid.is_none_or(|is_valid| is_valid(connection))
            },
            &self.node_lookup,
        )
    }

    /// The pointer moved while a connection is dragged.
    fn update_connection(&self, drag: &mut ConnectionDrag<N, E>) {
        drag.connection = None;
        let pointer = self.pane_to_flow(drag.pointer);
        let Some(from_node) = self.node_lookup.get(&drag.from.node_id) else {
            // the node was deleted: nothing can be connected, but the drag still gets its end event
            if let Some(state) = &mut drag.state {
                clear_target(state, pointer, drag.pointer);
                drag.to = drag.pointer;
            }
            return;
        };
        let radius = self.props.connection_radius;
        let closest = get_closest_handle(pointer, radius, &self.node_lookup, &drag.from);
        // the handle below the pointer wins over one whose center is closer
        let handle = self
            .handle_below(drag.pointer, &HandleRef::from(&drag.from))
            .or_else(|| closest.as_ref().map(HandleRef::from));
        let validation =
            handle.map(|handle| self.validate_connection(&handle, &drag.handle, &drag.callbacks));
        let handle_valid = validation.as_ref().is_some_and(|result| result.is_valid);
        let is_valid = is_connection_valid(closest.is_some(), handle_valid);

        let (connection, to_handle) = match validation {
            Some(result) => (Some(result.connection), result.to_handle),
            None => (None, None),
        };
        let snapped = to_handle.as_ref().filter(|_| handle_valid);
        drag.state = Some(ConnectionInProgress {
            is_valid,
            from: handle_center(from_node, &drag.from),
            from_position: drag.from.position,
            from_node: from_node.clone(),
            from_handle: drag.from.clone(),
            to: snapped.map_or(pointer, |handle| XYPosition {
                x: handle.x,
                y: handle.y,
            }),
            to_position: snapped.map_or(drag.from.position.opposite(), |handle| handle.position),
            to_node: to_handle
                .as_ref()
                .and_then(|handle| self.node_lookup.get(&handle.node_id).cloned()),
            to_handle,
            pointer: drag.pointer,
        });
        drag.connection = connection.filter(|_| handle_valid);
        drag.to = match &drag.state {
            Some(state) => {
                let Viewport { x, y, zoom } = self.viewport();
                XYPosition {
                    x: state.to.x * zoom + x,
                    y: state.to.y * zoom + y,
                }
            }
            None => drag.pointer,
        };
    }

    /// A connection was made.
    fn connect(
        &mut self,
        connection: Connection,
        of_handle: Option<OnHandleConnect>,
        cx: &mut Context<Self>,
    ) {
        if self.has_default_edges() {
            let edge = match &self.props.default_edge_options {
                Some(options) => options.new_edge(connection.clone()).into(),
                None => EdgeOrConnection::from(connection.clone()),
            };
            let (edges, errors) = collect_errors(|on_error| {
                let options = AddEdgeOptions {
                    on_error: Some(on_error),
                    ..AddEdgeOptions::default()
                };
                add_edge(edge, self.edges(), options)
            });
            self.report_errors(errors, cx);
            self.set_edges(edges, cx);
        }
        cx.emit(FlowEvent::Connect(connection.clone()));
        // deferred, so that it runs after the subscribers and may update the flow
        if let Some(on_connect) = of_handle {
            cx.defer(move |cx| on_connect(&connection, cx));
        }
    }

    /// Connects with two clicks instead of a drag.
    fn click_handle(&mut self, handle: HandleRef, cx: &mut Context<Self>) {
        let Some(from) = self.connection_click_start.take() else {
            cx.emit(FlowEvent::ClickConnectStart(handle.clone()));
            self.connection_click_start = Some(handle);
            return;
        };
        let callbacks = self.handle_callbacks.get(&handle).cloned();
        let callbacks = callbacks.unwrap_or_default();
        let result = self.validate_connection(&handle, &from, &callbacks);
        if result.is_valid {
            self.connect(result.connection, callbacks.on_connect, cx);
        }
        cx.emit(FlowEvent::ClickConnectEnd(None));
    }

    // --- selection rectangle ---

    /// `commitUserSelectionRect`
    fn update_user_selection(&mut self, selection: &UserSelection, cx: &mut Context<Self>) {
        let rect = self.selection_rect(selection);
        let Viewport { x, y, zoom } = self.viewport();
        let partially = self.props.selection_mode == SelectionMode::Partial;
        let nodes: HashSet<String> =
            get_nodes_inside(&self.node_lookup, rect, [x, y, zoom], partially, true)
                .into_iter()
                .filter(|node| self.is_node_selectable(node))
                .map(|node| node.id.clone())
                .collect();
        let selectable = self.edge_default(|options| options.selectable);
        let edges: HashSet<String> = nodes
            .iter()
            .filter_map(|id| self.connection_lookup.get(id))
            .flat_map(|connections| connections.values())
            .filter(|connection| {
                self.edge_lookup
                    .get(&connection.edge_id)
                    .is_some_and(|edge| edge.selectable.or(selectable).unwrap_or(true))
            })
            .map(|connection| connection.edge_id.clone())
            .collect();
        let (previous_nodes, previous_edges) = &self.box_selection;
        let (new_nodes, new_edges) = (&nodes != previous_nodes, &edges != previous_edges);
        let node_changes = new_nodes.then(|| get_selection_changes(&self.node_lookup, &nodes));
        let edge_changes = new_edges.then(|| get_selection_changes(&self.edge_lookup, &edges));
        self.box_selection = (nodes, edges);
        let node_changes = node_changes.into_iter().flatten().map(NodeChange::Select);
        self.emit_node_changes(node_changes.collect(), cx);
        let edge_changes = edge_changes.into_iter().flatten().map(EdgeChange::Select);
        self.emit_edge_changes(edge_changes.collect(), cx);
    }

    // --- viewport ---

    /// Reports a call that sets the viewport. A controlled flow does not show it by itself. d3 reports the whole move also when nothing changed. A
    /// transition reports from [`Self::tick`].
    pub(crate) fn viewport_set(&mut self, before: Viewport, cx: &mut Context<Self>) {
        cx.notify();
        if self.pan_zoom.is_animating() {
            return;
        }
        let viewport = self.report_viewport(before, cx);
        cx.emit(FlowEvent::Move(viewport));
        self.end_move_after(viewport, NEXT_TASK, cx);
    }

    /// `onViewportChange`, which gestures also call when nothing changed.
    fn report_viewport(&mut self, before: Viewport, cx: &mut Context<Self>) -> Viewport {
        cx.notify();
        let viewport = self.pan_zoom.viewport();
        if viewport != before && self.props.viewport.is_none() {
            self.follow_viewport(cx);
        }
        cx.emit(FlowEvent::ViewportChange(viewport));
        viewport
    }

    /// `onPanZoomEnd`. It waits while the wheel pans, so that a scroll has one end.
    pub(crate) fn end_move(&mut self, cx: &mut Context<Self>) {
        if !self.wheel_pans() {
            self.move_end = None;
            cx.emit(FlowEvent::MoveEnd(self.pan_zoom.viewport()));
            return;
        }
        self.end_move_after(self.pan_zoom.viewport(), WHEEL_IDLE, cx);
    }

    /// The viewport while a transition runs, for [`Self::end_interrupted`].
    fn transition_viewport(&self) -> Option<Viewport> {
        self.pan_zoom
            .is_animating()
            .then(|| self.pan_zoom.viewport())
    }

    /// d3's `interrupt`: a gesture that takes over from a transition ends its move, which React
    /// Flow reports in the next task.
    fn end_interrupted(&mut self, transition: Option<Viewport>, cx: &mut Context<Self>) {
        if let Some(viewport) = transition
            && !self.pan_zoom.is_animating()
        {
            self.end_move_after(viewport, NEXT_TASK, cx);
        }
    }

    fn wheel_pans(&self) -> bool {
        self.props.pan_zoom.pan_on_scroll || self.keys.pan_activation.is_pressed()
    }

    /// Replaces a `MoveEnd` that still waits. While the wheel pans, it waits longer.
    fn end_move_after(&mut self, viewport: Viewport, delay: Duration, cx: &mut Context<Self>) {
        let delay = if self.wheel_pans() { WHEEL_IDLE } else { delay };
        self.move_end = Some(Self::after(delay, cx, move |_, cx| {
            cx.emit(FlowEvent::MoveEnd(viewport));
        }));
    }

    fn after(
        delay: Duration,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, &mut Context<Self>) + 'static,
    ) -> Task<()> {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            this.update(cx, then).ok();
        })
    }

    /// Follows a change of the shown viewport with whatever the pointer is doing.
    pub(crate) fn follow_viewport(&mut self, cx: &mut Context<Self>) {
        match self.gesture.take() {
            Gesture::Connect(mut drag) => {
                let to = self.pane_to_flow(drag.to);
                if let Some(state) = &mut drag.state {
                    state.to = to;
                }
                self.gesture = Gesture::Connect(drag);
            }
            Gesture::Select(selection) => {
                // not yet for the pan of the first move, which selects afterwards
                if selection.auto_panning {
                    self.update_user_selection(&selection, cx);
                }
                self.gesture = Gesture::Select(selection);
            }
            // an uncontrolled flow moves the nodes in `tick`
            Gesture::Drag(mut drag) if drag.started && self.props.viewport.is_some() => {
                let position = self.pane_to_flow(drag.pointer);
                self.move_dragged_nodes(&mut drag, position, cx);
                self.gesture = Gesture::Drag(drag);
            }
            gesture => self.gesture = gesture,
        }
    }

    pub(crate) fn on_scroll(&mut self, event: &ScrollEvent, cx: &mut Context<Self>) -> bool {
        // a finger is not a wheel: a touch that catches the momentum of another list is not claimed
        if event.source == ScrollSource::Touch {
            return false;
        }
        self.sync_modifiers(event.modifiers);
        let options = self.props.pan_zoom.clone();
        let is_pinch = event.modifiers.control;
        let state = self.gesture_state();
        // `onWheel` of the pane: what is on an element does not get there
        let at = self.window_to_pane(event.position);
        let on_pane = self.target_at(at) == Target::Pane;
        if !options.takes_wheel(state, is_pinch) {
            if on_pane {
                cx.emit(FlowEvent::PaneScroll);
            }
            return false;
        }
        match options.wheel_action(state, is_pinch) {
            Some(WheelAction::Zoom) => {
                // gpui scrolls up with positive deltas, `PanZoom` with negative ones
                let (delta, unit) = match event.delta {
                    ScrollDelta::Pixels(delta) => (delta.y.as_f32(), WheelUnit::Pixels),
                    ScrollDelta::Lines(delta) => (delta.y, WheelUnit::Lines),
                };
                let pinch_on_mac = cfg!(target_os = "macos") && is_pinch;
                let delta = wheel_delta(-f64::from(delta), unit, pinch_on_mac);
                // an ignored wheel is not stopped by d3 either
                if !self.zoom_by_wheel(at, delta, cx) && on_pane {
                    cx.emit(FlowEvent::PaneScroll);
                }
            }
            Some(WheelAction::Pan) => {
                let before = self.viewport_before_change(cx);
                let delta = event.delta.pixel_delta(px(20.0));
                let transition = self.transition_viewport();
                self.pan_zoom.wheel_pan(
                    -f64::from(delta.x.as_f32()),
                    -f64::from(delta.y.as_f32()),
                    event.modifiers.shift,
                    &options,
                );
                self.end_interrupted(transition, cx);
                // React Flow reports these itself: the viewport first, then start or move
                let viewport = self.report_viewport(before, cx);
                cx.emit(match self.pan_scroll_end {
                    None => FlowEvent::MoveStart(viewport),
                    Some(_) => FlowEvent::Move(viewport),
                });
                self.pan_scroll_end = Some(Self::after(WHEEL_IDLE, cx, move |this, cx| {
                    this.pan_scroll_end = None;
                    cx.emit(FlowEvent::MoveEnd(viewport));
                }));
            }
            None => {
                if on_pane {
                    cx.emit(FlowEvent::PaneScroll);
                }
            }
        }
        true
    }

    /// A trackpad pinch, which browsers report as a wheel event with ctrl.
    pub(crate) fn on_pinch(&mut self, event: &PinchEvent, cx: &mut Context<Self>) -> bool {
        self.sync_modifiers(event.modifiers);
        let state = self.gesture_state();
        let at = self.window_to_pane(event.position);
        let on_pane = self.target_at(at) == Target::Pane;
        if !self.props.pan_zoom.zoom_on_pinch || state.user_selection_active {
            if on_pane {
                cx.emit(FlowEvent::PaneScroll);
            }
            return false;
        }
        let factor = (1.0 + f64::from(event.delta)).max(0.01);
        if !self.zoom_by_wheel(at, factor.log2(), cx) && on_pane {
            cx.emit(FlowEvent::PaneScroll);
        }
        true
    }

    /// Returns false for a wheel that is ignored.
    fn zoom_by_wheel(&mut self, at: XYPosition, delta: f64, cx: &mut Context<Self>) -> bool {
        let before = self.viewport_before_change(cx);
        // while the wheel pans, every pinch is a `d3Zoom.scaleTo`: start, zoom and end, also at
        // a zoom limit
        let transition = self.transition_viewport();
        if self.props.pan_zoom.pans_on_scroll(self.gesture_state()) {
            cx.emit(FlowEvent::MoveStart(before));
            self.pan_zoom.end_wheel();
            self.pan_zoom.wheel_zoom(at, delta);
            self.pan_zoom.end_wheel();
            self.end_interrupted(transition, cx);
            let viewport = self.report_viewport(before, cx);
            cx.emit(FlowEvent::Move(viewport));
            self.end_move(cx);
            return true;
        }
        // d3-zoom ignores a wheel at a zoom limit, unless a wheel move is running: then it still
        // reports the unchanged viewport
        let zoomed = self.pan_zoom.wheel_zoom(at, delta);
        if !zoomed && self.wheel_end.is_none() {
            return false;
        }
        self.end_interrupted(transition, cx);
        if self.wheel_end.is_none() {
            cx.emit(FlowEvent::MoveStart(before));
        }
        // Wheel events have no end, so the move ends when none arrived for a while.
        self.wheel_end = Some(Self::after(WHEEL_IDLE, cx, |this, cx| {
            this.wheel_end = None;
            this.pan_zoom.end_wheel();
            this.end_move(cx);
        }));
        let viewport = self.report_viewport(before, cx);
        cx.emit(FlowEvent::Move(viewport));
        true
    }

    // --- frames ---

    /// How far to pan in this 60th of a second because the pointer is at the edge of the pane.
    fn auto_pan(&self) -> XYPosition {
        let speed = self.props.auto_pan_speed;
        let pointer = match &self.gesture {
            Gesture::Drag(drag) if drag.auto_panning && self.props.auto_pan_on_node_drag => {
                return drag.auto_pan(self.dimensions(), speed, self.drag_context());
            }
            Gesture::Connect(drag) if drag.auto_panning && self.props.auto_pan_on_connect => {
                drag.pointer
            }
            Gesture::Select(selection)
                if selection.in_progress && self.props.auto_pan_on_selection =>
            {
                selection.pointer
            }
            _ => return XYPosition::default(),
        };
        let [x, y] = calc_auto_pan(pointer, self.dimensions(), speed, 40.0);
        XYPosition { x, y }
    }

    /// Whether the next frame has to be drawn without waiting for an event.
    pub(crate) fn needs_frame(&self) -> bool {
        let animated = self.edge_default(|options| options.animated);
        let hidden = self.edge_default(|options| options.hidden);
        self.pan_zoom.is_animating()
            || self.auto_pan() != XYPosition::default()
            || self.edges().iter().any(|edge| {
                edge.animated.or(animated) == Some(true) && edge.hidden.or(hidden) != Some(true)
            })
    }

    /// Advances transitions and auto panning.
    pub(crate) fn tick(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let first = self.last_tick.is_none();
        let elapsed = self
            .last_tick
            .map_or(Duration::from_secs_f64(FRAME), |last| now - last)
            .min(Duration::from_millis(50));
        self.last_tick = Some(now);
        cx.notify();

        let before = self.viewport_before_change(cx);
        if self.pan_zoom.is_animating() {
            self.pan_zoom.tick(elapsed);
            // d3 zooms in every frame, also when the viewport stays at a zoom limit
            let viewport = self.report_viewport(before, cx);
            cx.emit(FlowEvent::Move(viewport));
            if !self.pan_zoom.is_animating() {
                self.end_move(cx);
            }
            return;
        }
        // the first frame is one 60th, without what a `Duration` rounds away
        let frames = if first {
            1.0
        } else {
            elapsed.as_secs_f64() / FRAME
        };
        self.auto_pan_frames(frames, cx);
    }

    /// Pans for the pointer at the edge of the pane, by what `frames` 60ths of a second give.
    fn auto_pan_frames(&mut self, frames: f64, cx: &mut Context<Self>) {
        let XYPosition { x, y } = self.auto_pan();
        let delta = XYPosition {
            x: x * frames,
            y: y * frames,
        };
        let zoom = self.viewport().zoom;
        if !self.pan_by_pointer(delta, cx) {
            return;
        }
        // the viewport first, then the nodes that follow it
        if self.props.viewport.is_none()
            && matches!(self.gesture, Gesture::Drag(_))
            && let Gesture::Drag(mut drag) = self.gesture.take()
        {
            // `XYDrag` moves by what it asked for, also on an axis that the extent stopped
            let position = drag.position_after_pan(delta, zoom);
            self.move_dragged_nodes(&mut drag, position, cx);
            self.gesture = Gesture::Drag(drag);
        }
    }

    /// `panBy`. Returns whether the viewport changed.
    fn pan_by_pointer(&mut self, delta: XYPosition, cx: &mut Context<Self>) -> bool {
        if delta == XYPosition::default() {
            return false;
        }
        let before = self.viewport_before_change(cx);
        let moved = self.pan_zoom.pan_by(delta);
        // a transform of d3-zoom, which zooms, and ends in the next task, also if nothing changed
        let viewport = self.report_viewport(before, cx);
        cx.emit(FlowEvent::Move(viewport));
        self.end_move_after(viewport, NEXT_TASK, cx);
        moved
    }

    // --- keyboard ---

    fn set_key_codes(&mut self) {
        let props = &self.props;
        self.keys.set_key_codes([
            &props.delete_key_code,
            &props.selection_key_code,
            &props.multi_selection_key_code,
            &props.pan_activation_key_code,
            &props.zoom_activation_key_code,
        ]);
    }

    /// The modifiers of a pointer or wheel event, which win over what was remembered.
    pub(crate) fn sync_modifiers(&mut self, modifiers: Modifiers) {
        self.set_key_codes();
        self.keys.set_modifiers(modifiers, false);
    }

    /// Their keyups go elsewhere.
    pub(crate) fn lose_keys(&mut self, cx: &mut Context<Self>) {
        self.keys.reset();
        self.keys.modifiers = Modifiers::default();
        cx.notify();
    }

    fn delete_by_key(&mut self, cx: &mut Context<Self>) {
        self.delete_selected_elements(cx);
        self.nodes_selection_active = false;
    }

    pub(crate) fn on_modifiers_changed(
        &mut self,
        event: &ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_key_codes();
        let pressed = self.keys.set_modifiers(event.modifiers, true);
        if pressed.delete && self.has_focus(window) {
            self.delete_by_key(cx);
        }
        cx.notify();
    }

    pub(crate) fn on_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let modifiers = keystroke_modifiers(&event.keystroke, window);
        // keys typed into an input inside a node are not for us
        let focused = self.focused_element(window);
        if focused.is_none() && !self.focus_handle.is_focused(window) {
            self.sync_modifiers(modifiers);
            return;
        }
        self.set_key_codes();
        let key = event.keystroke.key.as_str();
        let pressed = self.keys.key_down(key, event.is_held, modifiers);
        cx.notify();
        // the element hears the key before `useKeyPress` deletes or pans
        let selected = !self.props.disable_keyboard_a11y
            && ELEMENT_SELECTION_KEYS.contains(&dom_key(key, modifiers.shift).0.as_str())
            && focused
                .as_ref()
                .is_some_and(|target| self.select_by_key(target, key == "escape", window, cx));
        if pressed.delete {
            self.delete_by_key(cx);
        } else if selected {
        } else if key == "tab" && !(modifiers.control || modifiers.alt || modifiers.platform) {
            if !self.move_focus(modifiers.shift, window, cx) {
                return;
            }
        } else if pressed.pan_activation
            || event.is_held && self.keys.pan_activation.matches_pressed()
        {
        } else if !self.props.disable_keyboard_a11y {
            let direction = match key {
                "up" => (0.0, -1.0),
                "down" => (0.0, 1.0),
                "left" => (-1.0, 0.0),
                "right" => (1.0, 0.0),
                // a focused element that can be selected only unselects itself, above
                "escape" if !self.takes_escape(focused.as_ref()) => {
                    let selected = self.nodes().iter().any(|node| node.selected == Some(true))
                        || self.edges().iter().any(|edge| edge.selected == Some(true));
                    if !selected {
                        // so that Escape can close what the flow is in, e.g. a dialog
                        return;
                    }
                    self.nodes_selection_active = false;
                    self.unselect_all(cx);
                    cx.stop_propagation();
                    return;
                }
                _ => return,
            };
            // `NodeWrapper`: a focused node moves the selection only if it is part of what moves
            if let Some(Target::Node(id)) = &focused
                && !self
                    .node_lookup
                    .get(id)
                    .is_some_and(|node| node.selected == Some(true) && self.is_node_draggable(node))
            {
                return;
            }
            let announce = match &focused {
                Some(Target::Node(id)) => Some((key, id.as_str())),
                _ => None,
            };
            if !self.move_selected_nodes(direction, modifiers.shift, announce, cx) {
                return;
            }
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }

    pub(crate) fn on_key_up(
        &mut self,
        event: &KeyUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_key_codes();
        let modifiers = keystroke_modifiers(&event.keystroke, window);
        let pressed = self.keys.key_up(&event.keystroke.key, modifiers);
        if pressed.delete && self.has_focus(window) {
            self.delete_by_key(cx);
        }
        cx.notify();
    }

    /// Moves the selected nodes: 5px per key press or one step of the snap grid, four times that
    /// with shift. Returns false if no selected node can move.
    fn move_selected_nodes(
        &mut self,
        direction: (f64, f64),
        fast: bool,
        // the key and the focused node, whose new position a screen reader is told
        announce: Option<(&str, &str)>,
        cx: &mut Context<Self>,
    ) -> bool {
        let grid = self.drag_context().snap_grid;
        let [x, y] = grid.unwrap_or([5.0, 5.0]);
        let factor = if fast { 4.0 } else { 1.0 };
        let by = XYPosition {
            x: direction.0 * x * factor,
            y: direction.1 * y * factor,
        };
        let before: Vec<_> = self
            .node_lookup
            .iter()
            .filter(|(_, node)| node.selected == Some(true))
            .map(|(id, node)| (id.clone(), node.internals.position_absolute))
            .collect();
        let (extent, origin) = (self.props.node_extent, self.props.node_origin);
        let draggable = self.props.nodes_draggable;
        let lookup = &mut self.node_lookup;
        let (items, errors) = collect_errors(|on_error| {
            let on_error = Some(on_error);
            move_selected_nodes(lookup, by, extent, origin, grid, draggable, on_error)
        });
        self.report_errors(errors, cx);
        self.update_node_positions(&items, false, cx);
        if let Some((key, id)) = announce
            && let Some(node) = self.node_lookup.get(id)
        {
            // `~~`, after snapping and clamping
            let XYPosition { x, y } = node.internals.position_absolute;
            let message = self.aria_labels().node_a11y_description_aria_live_message;
            self.aria_live_message = message(key, x as i64, y as i64);
        }
        if !self.has_default_nodes {
            // the owner decides whether the nodes move
            for (id, position) in before {
                if let Some(node) = self.node_lookup.get_mut(&id) {
                    node.internals.position_absolute = position;
                }
            }
        }
        !items.is_empty()
    }
}
