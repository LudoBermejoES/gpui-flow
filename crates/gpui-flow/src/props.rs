//! Props and events of [`Flow`](crate::Flow).

use std::{collections::HashMap, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, CursorStyle, Entity, Hsla, Pixels, SharedString, StyleRefinement, Task,
    Window, px, rgb, rgba,
};
use gpui_flow_core::{
    Connection, ConnectionLineType, ConnectionMode, CoordinateExtent, DefaultEdgeOptions,
    DeleteElements, EdgeBase, EdgeChange, EdgeStyle, FitViewOptionsBase, HandleBounds, HandleType,
    INFINITE_EXTENT, InternalNodeBase, KeyCode, NodeBase, NodeChange, NodeOrigin,
    OnBeforeDeleteResult, PanelPosition, PartialAriaLabelConfig, Position, SelectionMode, SnapGrid,
    Viewport, XYPosition, ZIndexMode,
};

use crate::{
    Flow, HandleRef, PanZoomOptions, TransitionOptions,
    edges::{BaseEdge, ConnectionLineProps, CustomMarker, EdgeProps},
    nodes::NodeProps,
};

pub type Node<N> = NodeBase<N>;
pub type Edge<E = ()> = EdgeBase<E>;

/// Custom data of a node. `label` is what the built-in node types show.
pub trait NodeData: Clone + 'static {
    fn label(&self) -> Option<SharedString> {
        None
    }
}

impl NodeData for () {}

impl NodeData for SharedString {
    fn label(&self) -> Option<SharedString> {
        Some(self.clone())
    }
}

/// Custom data of an edge.
pub trait EdgeData: Clone + Default + 'static {}

impl<T: Clone + Default + 'static> EdgeData for T {}

pub type NodeRenderer<N, E = ()> = Rc<dyn Fn(NodeProps<N, E>, &mut Window, &mut App) -> AnyElement>;
/// `nodeTypes`. The names of the built-in types replace them.
pub type NodeTypes<N, E = ()> = HashMap<String, NodeRenderer<N, E>>;
/// Also gets the flow, to read e.g. the nodes at both ends or what is hovered.
pub type EdgeRenderer<N, E = ()> = Rc<dyn Fn(&EdgeProps<E>, &Flow<N, E>) -> BaseEdge>;
/// `edgeTypes`. The names of the built-in types replace them.
pub type EdgeTypes<N, E = ()> = HashMap<String, EdgeRenderer<N, E>>;
/// `ConnectionLineComponent`
pub type ConnectionLineRenderer<N, E = ()> =
    Rc<dyn Fn(&ConnectionLineProps<N>, &Flow<N, E>) -> BaseEdge>;
pub type IsValidConnection = Rc<dyn Fn(&Connection) -> bool>;
/// Gets the elements that are about to be deleted, with children and connected edges. Answer with
/// `Task::ready(..)`, or with a task that waits, e.g. for a dialog.
///
/// It is also called when nothing is selected, with empty lists.
pub type OnBeforeDelete<N, E> =
    Rc<dyn Fn(DeleteElements<N, E>, &mut App) -> Task<OnBeforeDeleteResult<N, E>>>;

/// `experimental_useOnNodesChangeMiddleware`: gets the changes of nodes before they are applied
/// and reported, and returns the ones that are.
pub type NodeChangeMiddleware<N> = Rc<dyn Fn(Vec<NodeChange<N>>) -> Vec<NodeChange<N>>>;
/// [`NodeChangeMiddleware`] for edges.
pub type EdgeChangeMiddleware<E> = Rc<dyn Fn(Vec<EdgeChange<E>>) -> Vec<EdgeChange<E>>>;

/// Where a layer added with [`FlowProps::layers`] is painted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayerPosition {
    /// Below edges and nodes, e.g. a background.
    Background,
    /// Between edges and nodes. For an element on one edge use
    /// [`EdgeLabelRenderer`](crate::EdgeLabelRenderer).
    EdgeLabels,
    /// Above everything, e.g. panels and toolbars. Elements that should not let the pointer
    /// through to the flow need `.occlude()`.
    Foreground,
}

/// Renders a layer that covers the whole pane, in pane coordinates. It can read everything from the entity.
pub type LayerRenderer<N, E> = Rc<dyn Fn(&Entity<Flow<N, E>>, &mut Window, &mut App) -> AnyElement>;

/// The few tokens that most themes have. [`FlowTheme::from`] makes a theme for the whole flow out
/// of them, so that it looks like the rest of an app:
///
/// ```
/// # use gpui::{px, rgb};
/// # use gpui_flow::{FlowTheme, ThemeTokens};
/// let solarized_light = ThemeTokens {
///     background: rgb(0xfdf6e3).into(),
///     surface: rgb(0xeee8d5).into(),
///     border: rgb(0x93a1a1).into(),
///     text: rgb(0x586e75).into(),
///     muted: rgb(0x839496).into(),
///     accent: rgb(0x268bd2).into(),
///     radius: px(6.0),
/// };
/// let theme = FlowTheme {
///     // any part can still have its own color
///     edge_selected: rgb(0xd33682).into(),
///     ..FlowTheme::from(solarized_light)
/// };
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeTokens {
    /// Of the pane.
    pub background: Hsla,
    /// Of what lies on the pane: nodes, controls and the minimap.
    pub surface: Hsla,
    pub border: Hsla,
    pub text: Hsla,
    /// Edges and handles. Has to be visible on `background` and `surface`.
    pub muted: Hsla,
    /// What is selected or being changed.
    pub accent: Hsla,
    /// Of the corners of nodes, controls and the minimap.
    pub radius: Pixels,
}

impl From<ThemeTokens> for FlowTheme {
    fn from(tokens: ThemeTokens) -> Self {
        let ThemeTokens {
            background,
            surface,
            border,
            text,
            muted,
            accent,
            radius,
        } = tokens;
        Self {
            background,
            node: surface,
            node_group: surface.opacity(0.4),
            node_border: border,
            node_selected_border: accent,
            node_text: text,
            node_selected_shadow: accent,
            node_radius: radius,
            handle: muted,
            handle_border: surface,
            edge: muted,
            edge_selected: accent,
            edge_updating: accent,
            edge_label: text,
            edge_label_background: background,
            connection_line: accent,
            selection: accent.opacity(0.08),
            selection_border: accent.opacity(0.8),
            background_dots: border,
            background_lines: border.opacity(0.4),
            background_cross: border.opacity(0.6),
            minimap: surface,
            minimap_mask: background.opacity(0.6),
            minimap_node: muted.opacity(0.5),
            controls_button: surface,
            controls_button_hover: surface.blend(text.opacity(0.1)),
            controls_button_text: text,
            controls_button_border: border,
            panel_radius: radius,
            // text and background always have enough contrast
            tooltip: text,
            tooltip_text: background,
            resize_control: accent,
            resize_control_border: background,
            shadow: gpui::black().opacity(0.08),
        }
    }
}

/// Look of the built-in elements. Make it from the theme of an
/// app with [`ThemeTokens`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowTheme {
    pub background: Hsla,
    pub node: Hsla,
    pub node_group: Hsla,
    pub node_border: Hsla,
    pub node_selected_border: Hsla,
    pub node_text: Hsla,
    pub node_selected_shadow: Hsla,
    /// In flow units.
    pub node_radius: Pixels,
    pub handle: Hsla,
    pub handle_border: Hsla,
    pub edge: Hsla,
    pub edge_selected: Hsla,
    /// An edge whose end can be dragged from where the pointer is.
    pub edge_updating: Hsla,
    pub edge_label: Hsla,
    pub edge_label_background: Hsla,
    pub connection_line: Hsla,
    pub selection: Hsla,
    pub selection_border: Hsla,
    pub background_dots: Hsla,
    pub background_lines: Hsla,
    pub background_cross: Hsla,
    pub minimap: Hsla,
    pub minimap_mask: Hsla,
    pub minimap_node: Hsla,
    pub controls_button: Hsla,
    pub controls_button_hover: Hsla,
    pub controls_button_text: Hsla,
    pub controls_button_border: Hsla,
    /// Of the corners of `Controls` and `MiniMap`.
    pub panel_radius: Pixels,
    /// Of the buttons in `Controls`.
    pub tooltip: Hsla,
    pub tooltip_text: Hsla,
    pub resize_control: Hsla,
    pub resize_control_border: Hsla,
    /// Below `Controls` and hovered nodes.
    pub shadow: Hsla,
}

impl FlowTheme {
    pub fn light() -> Self {
        Self {
            background: rgb(0xffffff).into(),
            node: rgb(0xffffff).into(),
            node_group: rgba(0xf0f0f040).into(),
            node_border: rgb(0x1a192b).into(),
            node_selected_border: rgb(0x1a192b).into(),
            node_text: rgb(0x222222).into(),
            node_selected_shadow: rgb(0x1a192b).into(),
            node_radius: px(3.0),
            handle: rgb(0x1a192b).into(),
            handle_border: rgb(0xffffff).into(),
            edge: rgb(0xb1b1b7).into(),
            edge_selected: rgb(0x555555).into(),
            edge_updating: rgb(0x777777).into(),
            edge_label: rgb(0x000000).into(),
            edge_label_background: rgb(0xffffff).into(),
            connection_line: rgb(0xb1b1b7).into(),
            selection: rgba(0x0059dc14).into(),
            selection_border: rgba(0x0059dccc).into(),
            background_dots: rgb(0x91919a).into(),
            background_lines: rgb(0xeeeeee).into(),
            background_cross: rgb(0xe2e2e2).into(),
            minimap: rgb(0xffffff).into(),
            minimap_mask: rgba(0xf0f0f099).into(),
            minimap_node: rgb(0xe2e2e2).into(),
            controls_button: rgb(0xfefefe).into(),
            controls_button_hover: rgb(0xf4f4f4).into(),
            controls_button_text: rgb(0x000000).into(),
            controls_button_border: rgb(0xeeeeee).into(),
            panel_radius: px(0.0),
            tooltip: rgb(0x333333).into(),
            tooltip_text: rgb(0xffffff).into(),
            resize_control: rgb(0x3367d9).into(),
            resize_control_border: rgb(0xffffff).into(),
            shadow: gpui::black().opacity(0.08),
        }
    }

    pub fn dark() -> Self {
        Self {
            background: rgb(0x141414).into(),
            node: rgb(0x1e1e1e).into(),
            node_group: rgba(0xf0f0f040).into(),
            node_border: rgb(0x3c3c3c).into(),
            node_selected_border: rgb(0x3c3c3c).into(),
            node_text: rgb(0xf8f8f8).into(),
            node_selected_shadow: rgb(0x999999).into(),
            node_radius: px(3.0),
            handle: rgb(0xbebebe).into(),
            handle_border: rgb(0x1e1e1e).into(),
            edge: rgb(0x3e3e3e).into(),
            edge_selected: rgb(0x727272).into(),
            edge_updating: rgb(0x777777).into(),
            edge_label: rgb(0xf8f8f8).into(),
            edge_label_background: rgb(0x141414).into(),
            connection_line: rgb(0xb1b1b7).into(),
            selection: rgba(0xc8c8dc14).into(),
            selection_border: rgba(0xc8c8dccc).into(),
            background_dots: rgb(0x555555).into(),
            background_lines: rgb(0x333333).into(),
            background_cross: rgb(0x333333).into(),
            minimap: rgb(0x141414).into(),
            minimap_mask: rgba(0x3c3c3c99).into(),
            minimap_node: rgb(0x2b2b2b).into(),
            controls_button: rgb(0x2b2b2b).into(),
            controls_button_hover: rgb(0x3e3e3e).into(),
            controls_button_text: rgb(0xf8f8f8).into(),
            controls_button_border: rgb(0x5b5b5b).into(),
            panel_radius: px(0.0),
            tooltip: rgb(0x333333).into(),
            tooltip_text: rgb(0xffffff).into(),
            resize_control: rgb(0x3367d9).into(),
            resize_control_border: rgb(0xffffff).into(),
            shadow: gpui::black().opacity(0.08),
        }
    }
}

/// Mouse cursors of the flow. Elements in nodes and layers set
/// their own with `.cursor(..)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowCursors {
    /// While the pane can be dragged.
    pub pane: CursorStyle,
    pub pane_dragging: CursorStyle,
    /// Nodes that can be dragged.
    pub node: CursorStyle,
    pub node_dragging: CursorStyle,
    /// Edges, and nodes that can only be selected.
    pub selectable: CursorStyle,
    pub handle: CursorStyle,
    pub connecting: CursorStyle,
    /// The ends of edges that can be reconnected.
    pub edge_anchor: CursorStyle,
    /// While drawing a selection rectangle.
    pub selecting: CursorStyle,
    /// The box around selected nodes.
    pub nodes_selection: CursorStyle,
    /// Everywhere else.
    pub default: CursorStyle,
}

impl Default for FlowCursors {
    fn default() -> Self {
        Self {
            pane: CursorStyle::OpenHand,
            pane_dragging: CursorStyle::ClosedHand,
            node: CursorStyle::OpenHand,
            node_dragging: CursorStyle::ClosedHand,
            selectable: CursorStyle::PointingHand,
            handle: CursorStyle::Crosshair,
            connecting: CursorStyle::Crosshair,
            // gpui has no move cursor
            edge_anchor: CursorStyle::OpenHand,
            selecting: CursorStyle::PointingHand,
            nodes_selection: CursorStyle::OpenHand,
            default: CursorStyle::Arrow,
        }
    }
}

/// The options of a [`Flow`]. What happens in it is reported as [`FlowEvent`]s.
///
/// All of them can be changed later through [`Flow::props`], except the initial `nodes`,
/// `edges`, `default_nodes`, `default_edges`, `default_viewport` and `fit_view`.
pub struct FlowProps<N: NodeData, E: EdgeData = ()> {
    /// Nodes of a controlled flow: apply [`FlowEvent::NodesChange`] to your own list and hand it
    /// back with [`Flow::set_nodes`].
    pub nodes: Vec<Node<N>>,
    pub edges: Vec<Edge<E>>,
    /// Nodes of an uncontrolled flow, which applies all changes itself.
    pub default_nodes: Option<Vec<Node<N>>>,
    pub default_edges: Option<Vec<Edge<E>>>,
    pub node_types: NodeTypes<N, E>,
    pub edge_types: EdgeTypes<N, E>,
    pub layers: Vec<(LayerPosition, LayerRenderer<N, E>)>,
    /// To follow the theme of an app, make it from [`ThemeTokens`], and set it again when the theme
    /// of the app changes.
    pub theme: FlowTheme,
    /// Look of the whole pane, e.g. its background, border and font.
    pub style: StyleRefinement,
    /// Look of the rectangle that is drawn to select, on top of the theme.
    pub selection_style: StyleRefinement,
    /// Look of the box around the nodes that were selected with it.
    pub nodes_selection_style: StyleRefinement,
    pub cursors: FlowCursors,
    /// Markers for [`EdgeMarkerType::Custom`](crate::EdgeMarkerType::Custom), by id.
    pub markers: Rc<HashMap<String, CustomMarker>>,
    /// Used for all edges where they do not set an option themselves. `deletable` and `data` only
    /// get into new edges; a controlled flow adds them with [`DefaultEdgeOptions::new_edge`].
    pub default_edge_options: Option<DefaultEdgeOptions<E>>,
    /// Color of markers without their own. They have the color of their edge if it is `None`.
    pub default_marker_color: Option<Hsla>,

    /// Makes the viewport controlled: the flow always shows this one, and pan, zoom and `fit_view`
    /// only report the viewport they ask for with [`FlowEvent::ViewportChange`]. Write that one, a
    /// limited one or nothing back to this field and call `cx.notify()`. Do it while handling the
    /// event, because the flow continues from this field with the next frame.
    pub viewport: Option<Viewport>,
    pub default_viewport: Viewport,
    pub min_zoom: f64,
    pub max_zoom: f64,
    pub translate_extent: CoordinateExtent,
    pub fit_view: bool,
    pub fit_view_options: FitViewOptionsBase,
    /// `duration`, `ease` and `interpolate` of `fitViewOptions`.
    pub fit_view_transition: TransitionOptions,
    /// `panOnDrag`, `panOnScroll`, `zoomOnScroll`, `paneDragThreshold` and so on.
    pub pan_zoom: PanZoomOptions,
    pub only_render_visible_elements: bool,

    pub nodes_draggable: bool,
    pub nodes_connectable: bool,
    /// Whether the ends of edges can be dragged to other handles, [`Edge::reconnectable`] wins.
    /// Off by default, because it is up to the
    /// listener of [`FlowEvent::Reconnect`] to move the edge.
    pub edges_reconnectable: bool,
    /// Radius in flow units of the area that reconnects an edge.
    pub reconnect_radius: f64,
    /// Whether Tab reaches the nodes, [`Node::focusable`] wins. With
    /// `only_render_visible_elements` only the drawn nodes and edges take the focus. An input in a
    /// node comes after all nodes and edges, not after its node as in React Flow: gpui would sort
    /// a tab group of both behind the tab stops of the app. A node takes no key while something in it
    /// has the focus; in React Flow only an input keeps its keys.
    pub nodes_focusable: bool,
    /// Whether Tab reaches the edges, [`Edge::focusable`] wins.
    pub edges_focusable: bool,
    pub elements_selectable: bool,
    pub select_nodes_on_drag: bool,
    pub node_drag_threshold: f64,
    pub node_extent: CoordinateExtent,
    pub node_origin: NodeOrigin,
    pub snap_to_grid: bool,
    pub snap_grid: SnapGrid,
    pub elevate_nodes_on_select: bool,
    pub elevate_edges_on_select: bool,
    /// Logs the id and type of each node and edge change with `log::info!`.
    pub debug: bool,
    pub z_index_mode: ZIndexMode,

    pub connection_mode: ConnectionMode,
    pub connection_line_type: ConnectionLineType,
    pub connection_line_style: EdgeStyle,
    /// Renders the line while connecting. It has to apply `connection_line_style` itself, see
    /// [`BaseEdge::with_style`].
    pub connection_line_component: Option<ConnectionLineRenderer<N, E>>,
    pub connection_radius: f64,
    pub connection_drag_threshold: f64,
    pub connect_on_click: bool,
    pub is_valid_connection: Option<IsValidConnection>,
    /// Can cancel or change a deletion.
    pub on_before_delete: Option<OnBeforeDelete<N, E>>,
    /// Run in this order on the changes of gestures and of the methods of the instance, except
    /// `set_nodes`, `set_edges` and the edge that an uncontrolled flow adds on connect: those
    /// bypass them and report no change. They cannot use the flow, which is being changed.
    pub on_nodes_change_middleware: Vec<NodeChangeMiddleware<N>>,
    pub on_edges_change_middleware: Vec<EdgeChangeMiddleware<E>>,

    pub auto_pan_on_connect: bool,
    pub auto_pan_on_node_drag: bool,
    /// Centers a node that the keyboard focuses outside the view.
    pub auto_pan_on_node_focus: bool,
    pub auto_pan_on_selection: bool,
    /// Pixels per 60th of a second.
    pub auto_pan_speed: f64,

    pub selection_on_drag: bool,
    pub selection_mode: SelectionMode,
    /// The keys that delete the selection. Like the other key codes: a key with the name of the
    /// DOM, a combination like `Meta+a` or a list of which one is enough, and empty turns it off.
    /// Keys are heard while the flow has the focus.
    pub delete_key_code: KeyCode,
    pub pan_activation_key_code: KeyCode,
    pub selection_key_code: KeyCode,
    /// Defaults to Meta on macOS and Control elsewhere.
    pub multi_selection_key_code: KeyCode,
    /// Defaults to Meta on macOS and Control elsewhere.
    pub zoom_activation_key_code: KeyCode,
    pub disable_keyboard_a11y: bool,
    /// Replaces texts that a screen reader gets, see [`AriaLabelConfig`].
    pub aria_label_config: PartialAriaLabelConfig,
    /// Where the "React Flow" link of the xyflow authors is drawn. Unlike in React Flow it is off
    /// by default, `None`.
    pub attribution_position: Option<PanelPosition>,
    /// `proOptions.hideAttribution`: hides it whatever `attribution_position` says.
    pub hide_attribution: bool,
}

impl<N: NodeData, E: EdgeData> Default for FlowProps<N, E> {
    fn default() -> Self {
        let secondary = if cfg!(target_os = "macos") {
            "Meta"
        } else {
            "Control"
        };
        Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            default_nodes: None,
            default_edges: None,
            node_types: HashMap::new(),
            edge_types: HashMap::new(),
            layers: Vec::new(),
            theme: FlowTheme::light(),
            style: StyleRefinement::default(),
            selection_style: StyleRefinement::default(),
            nodes_selection_style: StyleRefinement::default(),
            cursors: FlowCursors::default(),
            markers: Rc::default(),
            default_edge_options: None,
            default_marker_color: None,
            viewport: None,
            default_viewport: Viewport::default(),
            min_zoom: 0.5,
            max_zoom: 2.0,
            translate_extent: INFINITE_EXTENT,
            fit_view: false,
            fit_view_options: FitViewOptionsBase::default(),
            fit_view_transition: TransitionOptions::default(),
            pan_zoom: PanZoomOptions::default(),
            only_render_visible_elements: false,
            nodes_draggable: true,
            nodes_connectable: true,
            edges_reconnectable: false,
            reconnect_radius: 10.0,
            nodes_focusable: true,
            edges_focusable: true,
            elements_selectable: true,
            select_nodes_on_drag: true,
            node_drag_threshold: 1.0,
            node_extent: INFINITE_EXTENT,
            node_origin: [0.0, 0.0],
            snap_to_grid: false,
            snap_grid: [15.0, 15.0],
            elevate_nodes_on_select: true,
            elevate_edges_on_select: true,
            debug: false,
            z_index_mode: ZIndexMode::Basic,
            connection_mode: ConnectionMode::Strict,
            connection_line_type: ConnectionLineType::Bezier,
            connection_line_style: EdgeStyle::default(),
            connection_line_component: None,
            connection_radius: 20.0,
            connection_drag_threshold: 1.0,
            connect_on_click: true,
            is_valid_connection: None,
            on_before_delete: None,
            on_nodes_change_middleware: Vec::new(),
            on_edges_change_middleware: Vec::new(),
            auto_pan_on_connect: true,
            auto_pan_on_node_drag: true,
            auto_pan_on_node_focus: true,
            auto_pan_on_selection: true,
            auto_pan_speed: 15.0,
            selection_on_drag: false,
            selection_mode: SelectionMode::Full,
            delete_key_code: "Backspace".into(),
            pan_activation_key_code: "Space".into(),
            selection_key_code: "Shift".into(),
            multi_selection_key_code: secondary.into(),
            zoom_activation_key_code: secondary.into(),
            disable_keyboard_a11y: false,
            aria_label_config: PartialAriaLabelConfig::default(),
            attribution_position: None,
            hide_attribution: false,
        }
    }
}

/// `FinalConnectionState`: how a connection gesture ended. Positions are in flow coordinates,
/// except `pointer`. The target fields are `None` without a handle below the end.
#[derive(Clone, Debug)]
pub struct FinalConnectionState<N: 'static = ()> {
    pub is_valid: Option<bool>,
    pub from: XYPosition,
    pub from_handle: HandleRef,
    pub from_position: Position,
    pub from_node: InternalNodeBase<N>,
    pub to: XYPosition,
    pub to_handle: Option<HandleBounds>,
    pub to_position: Option<Position>,
    pub to_node: Option<InternalNodeBase<N>>,
    /// The pointer relative to the pane, in pixels.
    pub pointer: XYPosition,
}

/// What happens in a flow. Listen with `cx.subscribe`; the flow can be updated from
/// within the listener.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum FlowEvent<N: 'static, E: 'static = ()> {
    NodesChange(Vec<NodeChange<N>>),
    EdgesChange(Vec<EdgeChange<E>>),

    NodeClick(Arc<Node<N>>),
    NodeDoubleClick(Arc<Node<N>>),
    NodeContextMenu(Arc<Node<N>>),
    NodeMouseEnter(Arc<Node<N>>),
    NodeMouseMove(Arc<Node<N>>),
    NodeMouseLeave(Arc<Node<N>>),
    NodeDragStart {
        node: Arc<Node<N>>,
        nodes: Vec<Arc<Node<N>>>,
    },
    NodeDrag {
        node: Arc<Node<N>>,
        nodes: Vec<Arc<Node<N>>>,
    },
    NodeDragStop {
        node: Arc<Node<N>>,
        nodes: Vec<Arc<Node<N>>>,
    },

    EdgeClick(Arc<Edge<E>>),
    EdgeDoubleClick(Arc<Edge<E>>),
    EdgeContextMenu(Arc<Edge<E>>),
    EdgeMouseEnter(Arc<Edge<E>>),
    EdgeMouseMove(Arc<Edge<E>>),
    EdgeMouseLeave(Arc<Edge<E>>),

    /// Emitted when dragging the box around a selection, each after its `NodeDrag` event.
    SelectionDragStart(Vec<Arc<Node<N>>>),
    SelectionDrag(Vec<Arc<Node<N>>>),
    SelectionDragStop(Vec<Arc<Node<N>>>),
    SelectionContextMenu(Vec<Arc<Node<N>>>),
    SelectionStart,
    SelectionEnd,

    /// A new connection. An uncontrolled flow has already added the edge.
    ///
    /// xyflow merges `defaultEdgeOptions` into what `onConnect` gets. This is only the
    /// connection, so that the event has one type; read `FlowProps::default_edge_options` to
    /// build the edge yourself.
    Connect(Connection),
    ConnectStart(HandleRef),
    ConnectEnd(FinalConnectionState<N>),
    ClickConnectStart(HandleRef),
    /// React Flow hands out the state of the dragged connection, of which there is none during a
    /// click connection: every field of it is null, here the whole state is `None`.
    ClickConnectEnd(Option<FinalConnectionState<N>>),

    /// An end of an edge was dropped on a valid handle. The flow does not change its edges, not
    /// even an uncontrolled one: pass the result of [`reconnect_edge`](crate::reconnect_edge) to
    /// [`Flow::set_edges`].
    Reconnect {
        edge: Arc<Edge<E>>,
        connection: Connection,
    },
    /// `handle_type` is the end that stays. `ConnectStart` follows.
    ReconnectStart {
        edge: Arc<Edge<E>>,
        handle_type: HandleType,
    },
    /// Emitted after `ConnectEnd`, also when the edge was not reconnected.
    ReconnectEnd {
        edge: Arc<Edge<E>>,
        handle_type: HandleType,
        state: FinalConnectionState<N>,
    },

    PaneClick,
    PaneContextMenu,
    PaneMouseEnter,
    PaneMouseMove,
    PaneMouseLeave,
    /// A wheel over the pane that neither pans nor zooms the flow.
    PaneScroll,

    /// Once, when the pane has its size.
    Init,
    /// The selected nodes and edges are others than before, also the first time.
    SelectionChange {
        nodes: Vec<Arc<Node<N>>>,
        edges: Vec<Arc<Edge<E>>>,
    },

    /// A new viewport. An uncontrolled flow already shows it, see [`FlowProps::viewport`].
    ViewportChange(Viewport),
    MoveStart(Viewport),
    Move(Viewport),
    MoveEnd(Viewport),

    /// `onError`: the id and the text of an error of xyflow, see
    /// <https://reactflow.dev/error>. They are also logged.
    Error {
        id: String,
        message: String,
    },

    /// Before the changes that remove them, and before `Delete`.
    NodesDelete(Vec<Arc<Node<N>>>),
    EdgesDelete(Vec<Arc<Edge<E>>>),
    /// Deleted by the delete key or [`Flow::delete_elements`].
    Delete {
        nodes: Vec<Arc<Node<N>>>,
        edges: Vec<Arc<Edge<E>>>,
    },
}
