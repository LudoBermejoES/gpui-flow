//! The [`Flow`] entity: state, changes and methods.

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

use futures_channel::oneshot;
use gpui::{
    Bounds, Context, EventEmitter, FocusHandle, Focusable, IntoElement, Pixels, Point, Render,
    Role, Subscription, Task, Window, div, point, prelude::*, px,
};
use gpui_flow_core::*;
use web_time::Instant;

use crate::{
    BaseEdge, ConnectableHandles, ConnectionLineProps, DragItems, Edge, EdgeData, EdgeProps,
    FlowEvent, FlowProps, HandleRef, Node, NodeData, PanZoom, TransitionOptions,
    canvas::FlowCanvas,
    components::attribution,
    edges::{built_in_type, edge_path_with, get_edge_path},
    interaction::{Finger, Gesture, Press},
    keys::Keys,
    nodes::{HandleCallbacks, RenderedDragHandle},
};

/// How [`Flow::screen_to_flow_position_with`] snaps. `None` follows the props of the flow.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SnapOptions {
    pub snap_to_grid: Option<bool>,
    pub snap_grid: Option<SnapGrid>,
}

/// What the pointer is over.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Pane,
    Node(String),
    Edge(String),
    /// The area around the end of an edge that reconnects it.
    EdgeAnchor {
        edge_id: String,
        end: HandleType,
    },
    Handle(HandleRef),
    /// The box around the nodes that were selected with a selection rectangle.
    NodesSelection,
}

/// A node or edge in paint order.
#[derive(Clone, Debug)]
pub(crate) enum RenderedItem {
    Edge {
        id: String,
        path: EdgePath,
        /// [`BaseEdge::interaction_width`], else that of the edge with its defaults.
        interaction_width: Option<f64>,
        /// Bounds of the label background in flow coordinates, it belongs to the edge.
        label: Option<Rect>,
    },
    Node {
        id: String,
    },
}

/// A flow of nodes and edges. Create it with `cx.new(|cx| Flow::new(props, cx))`, render it as a child
/// and subscribe to its [`FlowEvent`]s.
pub struct Flow<N: NodeData, E: EdgeData = ()> {
    /// Call `cx.notify()` after changing these.
    pub props: FlowProps<N, E>,
    pub(crate) focus_handle: FocusHandle,
    /// The tab stops of the drawn nodes and edges, by `Target::Node` and `Target::Edge`.
    pub(crate) focus_stops: HashMap<Target, FocusHandle>,
    /// The one that had the focus at the last draw.
    pub(crate) focused: Option<Target>,
    /// What a screen reader is told after the keys moved a node.
    pub(crate) aria_live_message: String,
    /// Gives the focus back to the flow at the next draw: a click unselected it.
    pub(crate) blur: Option<Target>,
    /// Where Tab goes on from after a blur, as the browser does: the stop that had the focus and
    /// those before it, so that its place is known once its element is gone.
    pub(crate) tab_from: Option<(FocusHandle, Vec<FocusHandle>)>,
    /// The stops of the last draw in their order.
    pub(crate) stop_order: Vec<FocusHandle>,

    nodes: Vec<Arc<Node<N>>>,
    pub(crate) node_lookup: NodeLookup<N>,
    pub(crate) parent_lookup: ParentLookup,
    pub(crate) has_default_nodes: bool,
    /// Whether the pane had a size. It stays so when the pane collapses.
    pub(crate) laid_out: bool,
    edges: Vec<Arc<Edge<E>>>,
    pub(crate) edge_lookup: EdgeLookup<E>,
    pub(crate) connection_lookup: ConnectionLookup,
    has_default_edges: bool,

    pub(crate) pan_zoom: PanZoom,
    pub(crate) origin: Point<Pixels>,
    /// `props.viewport` when `pan_zoom` last took it over.
    synced_viewport: Option<Viewport>,
    fit_view_queued: Option<(FitViewOptionsBase, TransitionOptions)>,
    /// The calls of `fit_view` share one result, which the last fit gives.
    fit_view_waiters: Vec<oneshot::Sender<bool>>,
    fit_view_running: Option<Task<()>>,

    /// The user node each measurement belongs to. A node is measured again when it changes.
    measured_nodes: HashMap<String, Arc<Node<N>>>,
    /// The rem size of the window they were measured with.
    measured_rem_size: Pixels,
    pub(crate) connectable_handles: ConnectableHandles,
    /// The handles that have callbacks of their own.
    pub(crate) handle_callbacks: HashMap<HandleRef, HandleCallbacks>,
    pub(crate) rendered: Vec<RenderedItem>,
    pub(crate) drag_handles: Vec<RenderedDragHandle>,

    pub(crate) keys: Keys,
    /// Releases the keys when the flow loses the focus.
    focus_out: Option<Subscription>,
    pub(crate) gesture: Gesture<N, E>,
    pub(crate) press: Option<Press<N>>,
    pub(crate) finger: Option<Finger>,
    /// For a double tap.
    pub(crate) last_tap: Option<crate::interaction::LastTap>,
    /// `hovered` is from a tap, not from a mouse: the finger left the pane with it.
    pub(crate) pane_left: bool,
    pub(crate) hovered: Option<Target>,
    pub(crate) nodes_selection_active: bool,
    /// The box around the selection is new, the next draw gives the flow the focus.
    pub(crate) focus_selection: bool,
    /// Ids of the nodes and edges in the last selection box. React Flow keeps them for the next
    /// box, which reports nothing while it holds the same ones.
    pub(crate) box_selection: (HashSet<String>, HashSet<String>),
    pub(crate) connection_click_start: Option<HandleRef>,
    pub(crate) wheel_end: Option<Task<()>>,
    pub(crate) pan_scroll_end: Option<Task<()>>,
    /// A `MoveEnd` that waits, see `end_move`.
    pub(crate) move_end: Option<Task<()>>,
    pub(crate) last_tick: Option<Instant>,
    pub(crate) started_at: Instant,
    /// Errors met while drawing or hit testing, by id and message, see `report_draw_errors`.
    draw_errors: RefCell<Vec<(String, String)>>,
    /// Those of the last frame, which are not reported again.
    drawn_errors: HashSet<(String, String)>,
    selection_check_queued: bool,
    /// Ids of the selection in the last `SelectionChange`.
    reported_selection: Option<(Vec<String>, Vec<String>)>,
}

impl<N: NodeData, E: EdgeData> EventEmitter<FlowEvent<N, E>> for Flow<N, E> {}

impl<N: NodeData, E: EdgeData> Focusable for Flow<N, E> {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    pub fn new(mut props: FlowProps<N, E>, cx: &mut Context<Self>) -> Self {
        let has_default_nodes = props.default_nodes.is_some();
        let has_default_edges = props.default_edges.is_some();
        let nodes = std::mem::take(&mut props.nodes);
        let nodes = props.default_nodes.take().unwrap_or(nodes);
        let edges = std::mem::take(&mut props.edges);
        let edges = props.default_edges.take().unwrap_or(edges);
        let pan_zoom = PanZoom::new(
            props.viewport.unwrap_or(props.default_viewport),
            props.min_zoom,
            props.max_zoom,
            props.translate_extent,
        );
        let fit_view_queued = props
            .fit_view
            .then(|| (props.fit_view_options.clone(), TransitionOptions::default()));

        let mut this = Self {
            props,
            focus_handle: cx.focus_handle(),
            focus_stops: HashMap::new(),
            focused: None,
            aria_live_message: String::new(),
            blur: None,
            tab_from: None,
            stop_order: Vec::new(),
            nodes: Vec::new(),
            node_lookup: NodeLookup::new(),
            parent_lookup: ParentLookup::new(),
            has_default_nodes,
            laid_out: false,
            edges: Vec::new(),
            edge_lookup: EdgeLookup::new(),
            connection_lookup: ConnectionLookup::new(),
            has_default_edges,
            pan_zoom,
            origin: Point::default(),
            synced_viewport: None,
            fit_view_queued,
            fit_view_waiters: Vec::new(),
            fit_view_running: None,
            measured_nodes: HashMap::new(),
            measured_rem_size: Pixels::ZERO,
            connectable_handles: ConnectableHandles::new(),
            handle_callbacks: HashMap::new(),
            rendered: Vec::new(),
            drag_handles: Vec::new(),
            keys: Keys::default(),
            focus_out: None,
            gesture: Gesture::None,
            press: None,
            finger: None,
            last_tap: None,
            pane_left: false,
            hovered: None,
            nodes_selection_active: false,
            focus_selection: false,
            box_selection: Default::default(),
            connection_click_start: None,
            wheel_end: None,
            pan_scroll_end: None,
            move_end: None,
            last_tick: None,
            started_at: cx.background_executor().now(),
            draw_errors: RefCell::default(),
            drawn_errors: HashSet::new(),
            selection_check_queued: false,
            reported_selection: None,
        };
        this.set_nodes(nodes.into_iter().map(Arc::new).collect(), cx);
        this.set_edges(edges.into_iter().map(Arc::new).collect(), cx);
        this
    }

    // --- nodes and edges ---

    pub fn nodes(&self) -> &[Arc<Node<N>>] {
        &self.nodes
    }

    pub fn edges(&self) -> &[Arc<Edge<E>>] {
        &self.edges
    }

    /// Nodes with the state the flow keeps for them, by id.
    pub fn node_lookup(&self) -> &NodeLookup<N> {
        &self.node_lookup
    }

    pub fn edge_lookup(&self) -> &EdgeLookup<E> {
        &self.edge_lookup
    }

    /// The edge with `default_edge_options` applied.
    pub(crate) fn resolve_edge(&self, edge: &Arc<Edge<E>>) -> Arc<Edge<E>> {
        match &self.props.default_edge_options {
            Some(options) => Arc::new(options.apply_to(edge)),
            None => edge.clone(),
        }
    }

    /// A single default option, for code that runs over all edges.
    pub(crate) fn edge_default<T>(
        &self,
        option: impl Fn(&DefaultEdgeOptions<E>) -> Option<T>,
    ) -> Option<T> {
        self.props.default_edge_options.as_ref().and_then(option)
    }

    /// That of the rendered edge, else of the edge with its defaults.
    pub(crate) fn interaction_width(&self, base: &BaseEdge, edge: &Edge<E>) -> Option<f64> {
        base.interaction_width
            .or(edge.interaction_width)
            .or(self.edge_default(|options| options.interaction_width))
    }

    pub(crate) fn edge_position(&self, edge: &Edge<E>) -> Option<EdgePosition> {
        get_edge_position(GetEdgePositionParams {
            id: &edge.id,
            source_node: self.node_lookup.get(&edge.source)?,
            source_handle: edge.source_handle.as_deref(),
            target_node: self.node_lookup.get(&edge.target)?,
            target_handle: edge.target_handle.as_deref(),
            connection_mode: self.props.connection_mode,
            on_error: Some(&|id, message| self.draw_error(id, message.to_string())),
        })
    }

    /// Path and style of an edge as its type renders it. `None` until its nodes are measured and
    /// while it is being reconnected.
    pub fn base_edge(&self, edge: &Arc<Edge<E>>) -> Option<BaseEdge> {
        let edge = &self.resolve_edge(edge);
        let (edge_type, position) = self.check_edge(edge);
        if self.reconnecting_edge() == Some(&edge.id) {
            return None;
        }
        let position = position?;
        let base = match self.props.edge_types.get(edge_type) {
            Some(renderer) => {
                let props = EdgeProps {
                    edge: edge.clone(),
                    position,
                    selected: edge.selected == Some(true),
                    selectable: self.is_edge_selectable(edge),
                    deletable: edge.deletable.unwrap_or(true),
                };
                renderer(&props, self)
            }
            None => {
                let line_type = built_in_type(edge_type).unwrap_or_default();
                let options = edge.path_options.unwrap_or_default();
                BaseEdge::from_edge(edge, edge_path_with(line_type, position, options))
            }
        };
        for marker in [&base.marker_start, &base.marker_end] {
            // a string marker of xyflow is the id of any SVG, here the flow has to know it
            if let Some(EdgeMarkerType::Custom(id)) = marker
                && !self.props.markers.contains_key(id)
            {
                self.draw_error("009", error_messages::error009(id));
            }
        }
        Some(base)
    }

    // --- errors ---

    /// What `EdgeWrapper` does before it knows whether the edge is drawn: the type it is drawn as
    /// and where it goes, with their errors.
    pub(crate) fn check_edge<'a>(&self, edge: &'a Edge<E>) -> (&'a str, Option<EdgePosition>) {
        // `edge.type || 'default'`
        let mut edge_type = edge.r#type.as_deref().filter(|name| !name.is_empty());
        if let Some(name) = edge_type
            && !self.props.edge_types.contains_key(name)
            && built_in_type(name).is_none()
        {
            self.draw_error("011", error_messages::error011(name));
            edge_type = None;
        }
        (edge_type.unwrap_or("default"), self.edge_position(edge))
    }

    /// gpui cannot tell whether anything subscribes, so every error is also logged.
    pub(crate) fn report_error(&self, id: &str, message: String, cx: &mut Context<Self>) {
        log::warn!("[xyflow error {id}] {message}");
        cx.emit(FlowEvent::Error {
            id: id.into(),
            message,
        });
    }

    pub(crate) fn report_errors(&self, errors: Vec<(String, String)>, cx: &mut Context<Self>) {
        for (id, message) in errors {
            self.report_error(&id, message, cx);
        }
    }

    pub(crate) fn draw_error(&self, id: &str, message: String) {
        self.draw_errors.borrow_mut().push((id.into(), message));
    }

    /// Called at the end of a frame. React Flow reports these with every render, here each one is
    /// reported when it appears.
    pub(crate) fn report_draw_errors(&mut self, cx: &mut Context<Self>) {
        let mut drawn = HashSet::new();
        let mut new = self.draw_errors.take();
        new.retain(|error| drawn.insert(error.clone()) && !self.drawn_errors.contains(error));
        self.drawn_errors = drawn;
        if new.is_empty() {
            return;
        }
        // deferred, gpui drops what a listener notifies while the flow is drawn
        let this = cx.entity();
        cx.defer(move |cx| this.update(cx, |this, cx| this.report_errors(new, cx)));
    }

    /// The line of the connection that is being dragged.
    pub(crate) fn connection_line(&self) -> Option<BaseEdge> {
        let connection = self.connection()?;
        let position = EdgePosition {
            source_x: connection.from.x,
            source_y: connection.from.y,
            target_x: connection.to.x,
            target_y: connection.to.y,
            source_position: connection.from_position,
            target_position: connection.to_position,
        };
        Some(match &self.props.connection_line_component {
            Some(component) => {
                let props = ConnectionLineProps {
                    position,
                    is_valid: connection.is_valid,
                    connection,
                };
                component(&props, self)
            }
            None => {
                let path = get_edge_path(self.props.connection_line_type, position);
                BaseEdge::new(path).with_style(&self.props.connection_line_style)
            }
        })
    }

    pub fn connection_lookup(&self) -> &ConnectionLookup {
        &self.connection_lookup
    }

    pub(crate) fn has_default_edges(&self) -> bool {
        self.has_default_edges
    }

    pub fn set_nodes(&mut self, nodes: Vec<Arc<Node<N>>>, cx: &mut Context<Self>) {
        let options = self.adopt_options();
        let result = adopt_user_nodes(
            &nodes,
            &mut self.node_lookup,
            &mut self.parent_lookup,
            &options,
        );
        self.nodes_selection_active &= result.has_selected_nodes;
        self.nodes = nodes;
        self.watch_selection(cx);
        cx.notify();
    }

    fn adopt_options(&self) -> UpdateNodesOptions {
        UpdateNodesOptions {
            node_origin: self.props.node_origin,
            node_extent: self.props.node_extent,
            elevate_nodes_on_select: self.props.elevate_nodes_on_select,
            z_index_mode: self.props.z_index_mode,
            check_equality: true,
        }
    }

    pub fn set_edges(&mut self, edges: Vec<Arc<Edge<E>>>, cx: &mut Context<Self>) {
        update_connection_lookup(&mut self.connection_lookup, &mut self.edge_lookup, &edges);
        self.edges = edges;
        self.watch_selection(cx);
        cx.notify();
    }

    pub fn add_nodes(&mut self, nodes: Vec<Node<N>>, cx: &mut Context<Self>) {
        let changes = nodes.into_iter().map(|node| {
            NodeChange::Add(AddChange {
                id: node.id.clone(),
                item: Arc::new(node),
                index: None,
            })
        });
        self.emit_node_changes(changes.collect(), cx);
    }

    pub fn add_edges(&mut self, edges: Vec<Edge<E>>, cx: &mut Context<Self>) {
        let changes = edges.into_iter().map(|edge| {
            EdgeChange::Add(AddChange {
                id: edge.id.clone(),
                item: Arc::new(edge),
                index: None,
            })
        });
        self.emit_edge_changes(changes.collect(), cx);
    }

    /// An unknown id reports nothing. A flow whose owner applies the changes knows an added node
    /// only once the owner has set it.
    pub fn update_node(
        &mut self,
        id: &str,
        update: impl Fn(&mut Node<N>) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.node_lookup.contains_key(id) {
            return;
        }
        let change = NodeChange::Update(UpdateChange {
            id: id.into(),
            item: Patch::new(update),
        });
        self.emit_node_changes(vec![change], cx);
    }

    pub fn update_node_data(
        &mut self,
        id: &str,
        update: impl Fn(&mut N) + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.node_lookup.contains_key(id) {
            return;
        }
        let change = NodeChange::Data(DataChange {
            id: id.into(),
            data: DataUpdate::Merge(Patch::new(update)),
        });
        self.emit_node_changes(vec![change], cx);
    }

    /// Deletes nodes with their children and connected edges, and the given edges. Elements with
    /// `deletable: Some(false)` stay. With `on_before_delete` this happens after its answer.
    pub fn delete_elements(&mut self, nodes: &[&str], edges: &[&str], cx: &mut Context<Self>) {
        let ids = |ids: &[&str]| ids.iter().map(|id| id.to_string()).collect();
        let elements = get_elements_to_remove(&ids(nodes), &ids(edges), &self.nodes, &self.edges);
        let Some(on_before_delete) = self.props.on_before_delete.clone() else {
            self.remove_elements(elements, cx);
            return;
        };
        // spawned, so that the callback can read and update the flow
        cx.spawn(async move |this, cx| {
            let answer = cx.update(|cx| on_before_delete(elements.clone(), cx)).await;
            this.update(cx, |this, cx| {
                this.remove_elements(answer.resolve(elements), cx);
            })
            .ok();
        })
        .detach();
    }

    fn remove_elements(&mut self, elements: DeleteElements<N, E>, cx: &mut Context<Self>) {
        let DeleteElements { nodes, edges } = elements;
        if nodes.is_empty() && edges.is_empty() {
            return;
        }
        let remove = |id: &String| RemoveChange { id: id.clone() };
        let edge_changes = edges
            .iter()
            .map(|edge| EdgeChange::Remove(remove(&edge.id)));
        let edge_changes = self.edge_middleware(edge_changes.collect());
        let removed: HashSet<&String> = edge_changes
            .iter()
            .filter_map(|change| match change {
                EdgeChange::Remove(change) => Some(&change.id),
                _ => None,
            })
            .collect();
        // without what a middleware kept
        let edges: Vec<_> = edges
            .into_iter()
            .filter(|edge| removed.contains(&edge.id))
            .collect();
        if !edges.is_empty() {
            cx.emit(FlowEvent::EdgesDelete(edges.clone()));
        }
        self.commit_edge_changes(edge_changes, cx);

        let node_changes = nodes
            .iter()
            .map(|node| NodeChange::Remove(remove(&node.id)));
        let node_changes = self.node_middleware(node_changes.collect());
        let removed: HashSet<&String> = node_changes
            .iter()
            .filter_map(|change| match change {
                NodeChange::Remove(change) => Some(&change.id),
                _ => None,
            })
            .collect();
        let nodes: Vec<_> = nodes
            .into_iter()
            .filter(|node| removed.contains(&node.id))
            .collect();
        if !nodes.is_empty() {
            cx.emit(FlowEvent::NodesDelete(nodes.clone()));
        }
        self.commit_node_changes(node_changes, cx);

        if !nodes.is_empty() || !edges.is_empty() {
            cx.emit(FlowEvent::Delete { nodes, edges });
        }
    }

    pub fn delete_selected_elements(&mut self, cx: &mut Context<Self>) {
        let (nodes, edges) = (self.nodes.clone(), self.edges.clone());
        let nodes = nodes.iter().filter(|node| node.selected == Some(true));
        let edges = edges.iter().filter(|edge| edge.selected == Some(true));
        let nodes: Vec<_> = nodes.map(|node| node.id.as_str()).collect();
        let edges: Vec<_> = edges.map(|edge| edge.id.as_str()).collect();
        self.delete_elements(&nodes, &edges, cx);
    }

    /// Applies changes in an uncontrolled flow and tells listeners about them.
    pub fn emit_node_changes(&mut self, changes: Vec<NodeChange<N>>, cx: &mut Context<Self>) {
        let changes = self.node_middleware(changes);
        self.commit_node_changes(changes, cx);
    }

    fn node_middleware(&self, mut changes: Vec<NodeChange<N>>) -> Vec<NodeChange<N>> {
        for middleware in &self.props.on_nodes_change_middleware {
            changes = middleware(changes);
        }
        changes
    }

    fn commit_node_changes(&mut self, changes: Vec<NodeChange<N>>, cx: &mut Context<Self>) {
        if changes.is_empty() {
            return;
        }
        self.log_changes("node", &changes);
        if self.has_default_nodes {
            let nodes =
                apply_node_changes(&self.nodes, &NodeChangeset::new(changes.iter().cloned()));
            self.set_nodes(nodes, cx);
        }
        cx.emit(FlowEvent::NodesChange(changes));
    }

    /// Only ids and types, the data of an element need not be printable.
    fn log_changes<C: ElementChange>(&self, kind: &str, changes: &[C]) {
        if !self.props.debug {
            return;
        }
        let changes = changes
            .iter()
            .map(|change| format!("{} {:?}", change.id(), change.change_type()));
        let changes = changes.collect::<Vec<_>>().join(", ");
        log::info!("React Flow: queue {kind} changes {changes}");
    }

    pub fn emit_edge_changes(&mut self, changes: Vec<EdgeChange<E>>, cx: &mut Context<Self>) {
        let changes = self.edge_middleware(changes);
        self.commit_edge_changes(changes, cx);
    }

    fn edge_middleware(&self, mut changes: Vec<EdgeChange<E>>) -> Vec<EdgeChange<E>> {
        for middleware in &self.props.on_edges_change_middleware {
            changes = middleware(changes);
        }
        changes
    }

    fn commit_edge_changes(&mut self, changes: Vec<EdgeChange<E>>, cx: &mut Context<Self>) {
        if changes.is_empty() {
            return;
        }
        self.log_changes("edge", &changes);
        if self.has_default_edges {
            let edges =
                apply_edge_changes(&self.edges, &EdgeChangeset::new(changes.iter().cloned()));
            self.set_edges(edges, cx);
        }
        cx.emit(FlowEvent::EdgesChange(changes));
    }

    /// `updateNodePositions`
    pub(crate) fn update_node_positions(
        &mut self,
        items: &DragItems,
        dragging: bool,
        cx: &mut Context<Self>,
    ) {
        let mut changes = Vec::with_capacity(items.len());
        let mut expand = Vec::new();
        for (id, item) in items {
            // a node that was deleted while dragged is still reported
            let node = self.node_lookup.get(id);
            let mut position = item.position;
            if let Some(node) = node
                && let (Some(true), Some(parent_id)) = (node.expand_parent, &node.parent_id)
            {
                position = XYPosition {
                    x: position.x.max(0.0),
                    y: position.y.max(0.0),
                };
                expand.push(ParentExpandChild {
                    id: id.clone(),
                    parent_id: parent_id.clone(),
                    rect: Rect {
                        x: item.position_absolute.x,
                        y: item.position_absolute.y,
                        width: item.measured.width,
                        height: item.measured.height,
                    },
                });
            }
            changes.push(NodeChange::Position(PositionChange {
                id: id.clone(),
                position: Some(position),
                position_absolute: None,
                dragging: Some(dragging),
            }));
        }
        if !expand.is_empty() {
            changes.extend(handle_expand_parent(
                &expand,
                &self.node_lookup,
                &self.parent_lookup,
                self.props.node_origin,
            ));
        }
        self.emit_node_changes(changes, cx);
    }

    // --- selection ---

    /// Selects exactly these nodes, or adds them while the multi selection key is pressed.
    pub fn add_selected_nodes(&mut self, ids: &[&str], cx: &mut Context<Self>) {
        let ids = ids.iter().map(|id| id.to_string()).collect();
        if self.multi_selection_active() {
            self.emit_node_changes(select_changes(ids, true, NodeChange::Select), cx);
        } else {
            self.select_only(&ids, &HashSet::new(), cx);
        }
    }

    pub fn add_selected_edges(&mut self, ids: &[&str], cx: &mut Context<Self>) {
        let ids = ids.iter().map(|id| id.to_string()).collect();
        if self.multi_selection_active() {
            self.emit_edge_changes(select_changes(ids, true, EdgeChange::Select), cx);
        } else {
            // React Flow reports the edges first here
            let edges = get_selection_changes(&self.edge_lookup, &ids);
            let nodes = get_selection_changes(&self.node_lookup, &HashSet::new());
            self.emit_edge_changes(edges.into_iter().map(EdgeChange::Select).collect(), cx);
            self.emit_node_changes(nodes.into_iter().map(NodeChange::Select).collect(), cx);
        }
    }

    pub(crate) fn select_only(
        &mut self,
        nodes: &HashSet<String>,
        edges: &HashSet<String>,
        cx: &mut Context<Self>,
    ) {
        let node_changes = get_selection_changes(&self.node_lookup, nodes);
        let edge_changes = get_selection_changes(&self.edge_lookup, edges);
        self.emit_node_changes(
            node_changes.into_iter().map(NodeChange::Select).collect(),
            cx,
        );
        self.emit_edge_changes(
            edge_changes.into_iter().map(EdgeChange::Select).collect(),
            cx,
        );
    }

    /// `unselectNodesAndEdges` for all elements
    pub fn unselect_all(&mut self, cx: &mut Context<Self>) {
        self.select_only(&HashSet::new(), &HashSet::new(), cx);
    }

    pub(crate) fn unselect_node(&mut self, id: &str, cx: &mut Context<Self>) {
        let ids = HashSet::from([id.to_string()]);
        self.emit_node_changes(select_changes(ids, false, NodeChange::Select), cx);
    }

    pub(crate) fn unselect_edge(&mut self, id: &str, cx: &mut Context<Self>) {
        let ids = HashSet::from([id.to_string()]);
        self.emit_edge_changes(select_changes(ids, false, EdgeChange::Select), cx);
    }

    pub(crate) fn multi_selection_active(&self) -> bool {
        self.keys.multi_selection.is_pressed()
    }

    /// `SelectionListener`: compares after the running update, so that a selection that moves
    /// from one element to another is reported once.
    fn watch_selection(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.selection_check_queued, true) {
            return;
        }
        let this = cx.entity();
        cx.defer(move |cx| this.update(cx, |this, cx| this.report_selection(cx)));
    }

    fn report_selection(&mut self, cx: &mut Context<Self>) {
        self.selection_check_queued = false;
        let selected = |node: &&InternalNodeBase<N>| node.selected == Some(true);
        let nodes: Vec<_> = self.node_lookup.values().filter(selected).collect();
        let edges = self.edge_lookup.values();
        let edges: Vec<_> = edges.filter(|edge| edge.selected == Some(true)).collect();
        let ids = (
            nodes.iter().map(|node| node.id.clone()).collect(),
            edges.iter().map(|edge| edge.id.clone()).collect(),
        );
        if self.reported_selection.as_ref() == Some(&ids) {
            return;
        }
        self.reported_selection = Some(ids);
        cx.emit(FlowEvent::SelectionChange {
            nodes: nodes
                .iter()
                .map(|node| node.internals.user_node.clone())
                .collect(),
            edges: edges.into_iter().cloned().collect(),
        });
    }

    // --- viewport ---

    pub fn viewport(&self) -> Viewport {
        self.props.viewport.unwrap_or(self.pan_zoom.viewport())
    }

    /// Continues from the controlled viewport, whatever the app made of the
    /// last change.
    pub(crate) fn sync_viewport(&mut self, cx: &mut Context<Self>) {
        let changed = self.synced_viewport != self.props.viewport;
        self.synced_viewport = self.props.viewport;
        let Some(viewport) = self.props.viewport else {
            return;
        };
        if self.pan_zoom.viewport() != viewport {
            let was_animating = self.pan_zoom.is_animating();
            self.pan_zoom
                .set_viewport(viewport, TransitionOptions::default());
            if was_animating {
                cx.emit(FlowEvent::MoveEnd(viewport));
            }
        }
        if changed {
            self.follow_viewport(cx);
        }
    }

    /// The viewport that a change starts from, for [`Self::viewport_set`].
    pub(crate) fn viewport_before_change(&mut self, cx: &mut Context<Self>) -> Viewport {
        if self.synced_viewport != self.props.viewport {
            self.sync_viewport(cx);
        }
        self.pan_zoom.viewport()
    }

    /// Size of the pane in pixels.
    pub fn dimensions(&self) -> Dimensions {
        let (width, height) = self.pan_zoom.size();
        Dimensions { width, height }
    }

    /// Like the zoom calls, `set_center` and `fit_bounds`: resolves with `false` and changes
    /// nothing before the pane has a size, start with `default_viewport` instead.
    pub fn set_viewport(
        &mut self,
        viewport: Viewport,
        options: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if !self.viewport_initialized() {
            return Task::ready(false);
        }
        let before = self.viewport_before_change(cx);
        self.pan_zoom.set_viewport(viewport, options);
        self.finish(before, cx)
    }

    /// `setViewportConstrained`: applies `translate_extent`.
    pub fn set_viewport_constrained(&mut self, viewport: Viewport, cx: &mut Context<Self>) {
        let before = self.viewport_before_change(cx);
        self.pan_zoom.set_viewport_constrained(viewport);
        self.viewport_set(before, cx);
    }

    /// `panBy` in pixels
    pub fn pan_by(&mut self, delta: XYPosition, cx: &mut Context<Self>) -> bool {
        if !self.viewport_initialized() {
            return false;
        }
        if delta == XYPosition::default() {
            return false;
        }
        let before = self.viewport_before_change(cx);
        let moved = self.pan_zoom.pan_by(delta);
        self.viewport_set(before, cx);
        moved
    }

    pub fn zoom_in(&mut self, options: TransitionOptions, cx: &mut Context<Self>) -> Task<bool> {
        self.zoom_by(1.2, options, cx)
    }

    pub fn zoom_out(&mut self, options: TransitionOptions, cx: &mut Context<Self>) -> Task<bool> {
        self.zoom_by(1.0 / 1.2, options, cx)
    }

    /// `scaleBy`
    pub fn zoom_by(
        &mut self,
        factor: f64,
        options: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if !self.viewport_initialized() {
            return Task::ready(false);
        }
        let before = self.viewport_before_change(cx);
        self.pan_zoom.scale_by(factor, options);
        self.finish(before, cx)
    }

    /// `scaleTo`
    pub fn zoom_to(
        &mut self,
        zoom: f64,
        options: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        if !self.viewport_initialized() {
            return Task::ready(false);
        }
        let before = self.viewport_before_change(cx);
        self.pan_zoom.scale_to(zoom, options);
        self.finish(before, cx)
    }

    /// Centers a flow position. `zoom` defaults to `max_zoom`.
    pub fn set_center(
        &mut self,
        center: XYPosition,
        zoom: Option<f64>,
        options: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let zoom = zoom.unwrap_or(self.props.max_zoom);
        let Dimensions { width, height } = self.dimensions();
        let viewport = Viewport {
            x: width / 2.0 - center.x * zoom,
            y: height / 2.0 - center.y * zoom,
            zoom,
        };
        self.set_viewport(viewport, options, cx)
    }

    /// Fits the nodes into the pane with the next frame, when new nodes have been measured.
    pub fn fit_view(
        &mut self,
        options: FitViewOptionsBase,
        transition: TransitionOptions,
        cx: &mut Context<Self>,
    ) -> Task<bool> {
        let (done, finished) = oneshot::channel();
        self.fit_view_waiters.push(done);
        self.fit_view_queued = Some((options, transition));
        cx.notify();
        Self::report(finished, cx)
    }

    /// The end of a call that changes the viewport.
    fn finish(&mut self, before: Viewport, cx: &mut Context<Self>) -> Task<bool> {
        let finished = self.pan_zoom.finished();
        self.viewport_set(before, cx);
        Self::report(finished, cx)
    }

    /// Dropping the task does not stop the transition.
    fn report(finished: oneshot::Receiver<bool>, cx: &mut Context<Self>) -> Task<bool> {
        cx.foreground_executor()
            .spawn(async move { finished.await.unwrap_or(false) })
    }

    /// Converts a window position to a flow position, on the grid if `snap_to_grid` is set.
    pub fn screen_to_flow_position(&self, position: Point<Pixels>) -> XYPosition {
        self.screen_to_flow_position_with(position, SnapOptions::default())
    }

    pub fn screen_to_flow_position_with(
        &self,
        position: Point<Pixels>,
        options: SnapOptions,
    ) -> XYPosition {
        let position = self.pane_to_flow(self.window_to_pane(position));
        if options.snap_to_grid.unwrap_or(self.props.snap_to_grid) {
            snap_position(position, options.snap_grid.unwrap_or(self.props.snap_grid))
        } else {
            position
        }
    }

    /// Converts a flow position to a window position.
    pub fn flow_to_screen_position(&self, position: XYPosition) -> Point<Pixels> {
        let Viewport { x, y, zoom } = self.viewport();
        self.origin
            + point(
                px((position.x * zoom + x) as f32),
                px((position.y * zoom + y) as f32),
            )
    }

    pub(crate) fn window_to_pane(&self, position: Point<Pixels>) -> XYPosition {
        let position = position - self.origin;
        XYPosition {
            x: position.x.as_f32().into(),
            y: position.y.as_f32().into(),
        }
    }

    pub(crate) fn pane_to_flow(&self, position: XYPosition) -> XYPosition {
        let Viewport { x, y, zoom } = self.viewport();
        XYPosition {
            x: (position.x - x) / zoom,
            y: (position.y - y) / zoom,
        }
    }

    // --- layout, called by the canvas element ---

    pub(crate) fn set_bounds(
        &mut self,
        bounds: Bounds<Pixels>,
        rem_size: Pixels,
        cx: &mut Context<Self>,
    ) {
        if self.measured_rem_size != rem_size {
            self.measured_rem_size = rem_size;
            self.measured_nodes.clear();
        }
        let first = !self.laid_out;
        self.origin = bounds.origin;
        self.pan_zoom.set_size(
            bounds.size.width.as_f32().into(),
            bounds.size.height.as_f32().into(),
        );
        self.pan_zoom
            .set_scale_extent(self.props.min_zoom, self.props.max_zoom);
        self.pan_zoom
            .set_translate_extent(self.props.translate_extent);
        if first {
            self.pan_zoom.set_viewport_constrained(self.viewport());
            // `viewport_initialized` turns true, with no nodes nothing else notifies.
            // A pane without a size stays `first`, notifying would draw it again without end.
            if self.dimensions() != Dimensions::default() {
                self.laid_out = true;
                Self::notify_after_draw(cx);
                let this = cx.entity();
                cx.defer(move |cx| this.update(cx, |_, cx| cx.emit(FlowEvent::Init)));
            }
        }
        self.sync_viewport(cx);
    }

    pub(crate) fn nodes_to_measure(&self) -> Vec<String> {
        self.node_lookup
            .iter()
            .filter(|(id, node)| {
                // shortcut: a custom node that resizes itself without a change to its node keeps
                // its old bounds, call `update_node_internals` for it,
                // measure all nodes per frame if this turns out to matter
                let current = self
                    .measured_nodes
                    .get(*id)
                    .is_some_and(|measured| Arc::ptr_eq(measured, &node.internals.user_node));
                node.hidden != Some(true) && !current
            })
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Measures nodes again whose handles or size changed without a change to the node.
    pub fn update_node_internals(&mut self, ids: &[&str], cx: &mut Context<Self>) {
        for id in ids {
            self.measured_nodes.remove(*id);
        }
        cx.notify();
    }

    pub(crate) fn apply_measurements(
        &mut self,
        mut updates: Vec<InternalNodeUpdate>,
        cx: &mut Context<Self>,
    ) {
        for update in &mut updates {
            if let Some(node) = self.node_lookup.get(&update.id) {
                let node = node.internals.user_node.clone();
                let declared = node.handles.is_some();
                // React Flow keeps declared handles when only the node changed
                if self
                    .measured_nodes
                    .insert(update.id.clone(), node)
                    .is_some()
                    && declared
                {
                    update.force = false;
                }
            }
        }
        self.measured_nodes
            .retain(|id, _| self.node_lookup.contains_key(id));
        let result = update_node_internals(
            &updates,
            &mut self.node_lookup,
            &mut self.parent_lookup,
            self.props.node_origin,
            self.props.node_extent,
            self.props.z_index_mode,
        );
        self.emit_node_changes(result.changes, cx);
        Self::notify_after_draw(cx);
    }

    /// gpui drops the notification of a change made while it draws, which `cx.observe` then
    /// never sees.
    fn notify_after_draw(cx: &mut Context<Self>) {
        let this = cx.entity();
        cx.defer(move |cx| this.update(cx, |_, cx| cx.notify()));
    }

    /// Runs a queued `fit_view` once all nodes have a size.
    pub(crate) fn resolve_fit_view(&mut self, cx: &mut Context<Self>) {
        let measured = self.node_lookup.values().all(|node| {
            node.hidden == Some(true)
                || (node.measured.width.is_some() && node.measured.height.is_some())
        });
        let Dimensions { width, height } = self.dimensions();
        if !measured || self.node_lookup.is_empty() || width <= 0.0 || height <= 0.0 {
            return;
        }
        let Some((options, transition)) = self.fit_view_queued.take() else {
            return;
        };
        let viewport = fit_viewport(
            &self.node_lookup,
            width,
            height,
            self.props.min_zoom,
            self.props.max_zoom,
            &options,
        );
        let Some(viewport) = viewport else {
            // nothing to fit, a running transition stays with who started it
            self.fit_view_running = None;
            self.end_fit(true);
            return;
        };
        let before = self.viewport_before_change(cx);
        self.pan_zoom.set_viewport(viewport, transition);
        self.viewport_set(before, cx);
        Self::notify_after_draw(cx);
        // replacing the task forgets the fit that this one interrupted
        let finished = self.pan_zoom.finished();
        self.fit_view_running = Some(cx.spawn(async move |this, cx| {
            let ended = finished.await.unwrap_or(false);
            this.update(cx, |this, _| this.end_fit(ended)).ok();
        }));
    }

    fn end_fit(&mut self, ended: bool) {
        for waiter in self.fit_view_waiters.drain(..) {
            waiter.send(ended).ok();
        }
    }
}

fn select_changes<C>(
    ids: HashSet<String>,
    selected: bool,
    change: impl Fn(SelectionChange) -> C,
) -> Vec<C> {
    ids.into_iter()
        .map(|id| change(SelectionChange { id, selected }))
        .collect()
}

impl<N: NodeData, E: EdgeData> Render for Flow<N, E> {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // also when the window is deactivated
        if self.focus_out.is_none() {
            let focus = self.focus_handle.clone();
            self.focus_out = Some(cx.on_focus_out(&focus, window, |this, _, _, cx| {
                this.lose_keys(cx);
                this.tab_from = None;
            }));
        }
        self.keep_focus(window, cx);
        let mut pane = div()
            .size_full()
            .overflow_hidden()
            .bg(self.props.theme.background);
        pane.style().refine(&self.props.style);
        let attribution = self
            .props
            .attribution_position
            .filter(|_| !self.props.hide_attribution)
            .map(|position| attribution(position, &self.props.theme));
        pane.id("flow")
            .role(Role::Application)
            .track_focus(&self.focus_handle)
            .key_context("Flow")
            .on_key_down(cx.listener(Self::on_key_down))
            .on_key_up(cx.listener(Self::on_key_up))
            .on_modifiers_changed(cx.listener(Self::on_modifiers_changed))
            .child(FlowCanvas::new(cx.entity()))
            .children(attribution)
    }
}
