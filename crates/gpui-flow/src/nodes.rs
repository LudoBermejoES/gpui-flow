//! What a node is rendered with: [`NodeProps`], [`Handle`] and the built-in node types.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, Bounds, BoxShadow, Entity, IntoElement, Length, ParentElement, Pixels,
    RenderOnce, StyleRefinement, Styled, Window, canvas, div, point, prelude::*, px, relative,
};
use gpui_flow_core::{Connection, Dimensions, HandleType, Position, XYPosition};

use crate::{
    EdgeData, Flow, FlowTheme, HandleConnectable, HandleRef, IsValidConnection, Node, NodeData,
    style::{scaled, take_frame},
};

/// A handle as it was laid out, in window coordinates.
pub(crate) struct RenderedHandle {
    pub handle: HandleRef,
    pub position: Position,
    pub bounds: Bounds<Pixels>,
    pub connectable: HandleConnectable,
    pub callbacks: HandleCallbacks,
}

/// `onConnect` of a `Handle`.
pub(crate) type OnHandleConnect = Rc<dyn Fn(&Connection, &mut App)>;

/// What a [`Handle`] does on its own. Apart from [`HandleConnectable`], which is `Copy`.
#[derive(Clone, Default)]
pub(crate) struct HandleCallbacks {
    pub is_valid_connection: Option<IsValidConnection>,
    pub on_connect: Option<OnHandleConnect>,
}

/// An element that was marked with [`NodeProps::drag_handle`], in window coordinates.
pub(crate) struct RenderedDragHandle {
    pub node_id: String,
    pub name: String,
    pub bounds: Bounds<Pixels>,
}

#[derive(Default)]
pub(crate) struct RenderedHandles {
    pub handles: Vec<RenderedHandle>,
    pub drag_handles: Vec<RenderedDragHandle>,
}

pub(crate) type HandleCollector = Rc<RefCell<RenderedHandles>>;

/// Props of a node renderer, see `node_types`.
///
/// gpui cannot scale an element tree, so a node has to render at the current zoom. Lengths in rem
/// (`text_sm`, `p_2`, `w_40`) scale on their own, use [`NodeProps::px`] for the others
/// instead of multiplying by `zoom`. Wrap interactive elements like inputs and buttons in an element
/// with `.occlude()`, otherwise pressing them also drags the node.
pub struct NodeProps<N: NodeData, E: EdgeData = ()> {
    pub id: String,
    pub node: Arc<Node<N>>,
    pub selected: bool,
    /// Whether the node has the focus, for a custom node to show where Tab went. The built-in
    /// types look selected then.
    pub focused: bool,
    pub dragging: bool,
    pub selectable: bool,
    pub draggable: bool,
    pub is_connectable: bool,
    pub position_absolute: XYPosition,
    pub z_index: i64,
    pub zoom: f32,
    pub theme: FlowTheme,
    /// To read anything else, e.g. the connection that is being dragged.
    pub flow: Entity<Flow<N, E>>,
    /// The size the node has to fill, unknown while it is being measured.
    pub(crate) measured: Option<Dimensions>,
    pub(crate) handles: HandleCollector,
}

impl<N: NodeData, E: EdgeData> NodeProps<N, E> {
    /// A length in flow units at the current zoom.
    pub fn px(&self, length: f32) -> Pixels {
        px(length * self.zoom)
    }

    /// [`Node::style`] at the current zoom. A custom node has to apply it itself, to the element it
    /// is meant for: `element.style().refine(&props.style())`.
    pub fn style(&self) -> StyleRefinement {
        scaled(&self.node.style, self.zoom)
    }

    /// Add this to an element to make it a drag handle: a node whose
    /// [`drag_handle`](Node::drag_handle) is `name` can only be dragged by such elements. The
    /// element has to be `relative()`.
    pub fn drag_handle(&self, name: impl Into<String>) -> AnyElement {
        let (node_id, name) = (self.id.clone(), name.into());
        let collector = self.handles.clone();
        canvas(
            move |bounds, window, _| {
                let bounds = bounds.intersect(&window.content_mask().bounds);
                collector
                    .borrow_mut()
                    .drag_handles
                    .push(RenderedDragHandle {
                        node_id,
                        name,
                        bounds,
                    });
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    /// A handle at a side of the node. The element it is added to has to be `relative()`. gpui
    /// paints the border of that element above the handle.
    pub fn handle(&self, r#type: HandleType, position: Position) -> Handle {
        Handle {
            handle: HandleRef {
                node_id: self.id.clone(),
                id: None,
                r#type,
            },
            position,
            connectable: HandleConnectable {
                connectable: self.is_connectable,
                ..HandleConnectable::default()
            },
            callbacks: HandleCallbacks::default(),
            zoom: self.zoom,
            theme: self.theme,
            collector: self.handles.clone(),
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

/// A point where connections start and end. Style it like a `div`; set `left` or `top` in percent
/// to spread several handles along a side.
#[derive(IntoElement)]
pub struct Handle {
    handle: HandleRef,
    position: Position,
    connectable: HandleConnectable,
    callbacks: HandleCallbacks,
    zoom: f32,
    theme: FlowTheme,
    collector: HandleCollector,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Handle {
    /// Needed if a node has several handles of the same type.
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.handle.id = Some(id.into());
        self
    }

    pub fn is_connectable(mut self, connectable: bool) -> Self {
        self.connectable.connectable = connectable;
        self
    }

    pub fn is_connectable_start(mut self, connectable: bool) -> Self {
        self.connectable.start = connectable;
        self
    }

    pub fn is_connectable_end(mut self, connectable: bool) -> Self {
        self.connectable.end = connectable;
        self
    }

    /// Replaces [`is_valid_connection`](crate::FlowProps::is_valid_connection) of the flow for the
    /// connections that are dragged from this handle, and for those that end on it with a click.
    ///
    /// It cannot read the flow, which is being updated then: capture the data that it needs.
    pub fn is_valid_connection(mut self, valid: impl Fn(&Connection) -> bool + 'static) -> Self {
        self.callbacks.is_valid_connection = Some(Rc::new(valid));
        self
    }

    /// Runs after [`FlowEvent::Connect`](crate::FlowEvent::Connect), for the connections that are
    /// dragged from this handle, and for those that end on it with a click.
    ///
    /// Unlike in xyflow, the connection comes without `default_edge_options`. The flow keeps the
    /// closure: capture `props.flow.downgrade()`, not the flow.
    pub fn on_connect(mut self, connected: impl Fn(&Connection, &mut App) + 'static) -> Self {
        self.callbacks.on_connect = Some(Rc::new(connected));
        self
    }
}

impl Styled for Handle {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// E.g. an icon.
impl ParentElement for Handle {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Handle {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let size = px(6.0 * self.zoom);
        let border = px(self.zoom);
        let offset = -size / 2.0;
        let Self {
            handle,
            position,
            connectable,
            callbacks,
            collector,
            ..
        } = self;

        let mut element = div().absolute().size(size);
        element = match position {
            Position::Top => element.top_0().left(relative(0.5)),
            Position::Bottom => element.bottom_0().left(relative(0.5)),
            Position::Left => element.left_0().top(relative(0.5)),
            Position::Right => element.right_0().top(relative(0.5)),
        };
        // centers the handle on the side of the node
        element = match position {
            Position::Top => element.mt(offset).ml(offset),
            Position::Bottom => element.mb(offset).ml(offset),
            Position::Left => element.ml(offset).mt(offset),
            Position::Right => element.mr(offset).mt(offset),
        };
        element = element
            .rounded_full()
            .border(border)
            .border_color(self.theme.handle_border)
            .bg(self.theme.handle);
        element.style().refine(&self.style);

        element.children(self.children).child(
            canvas(
                move |bounds, _, _| {
                    collector.borrow_mut().handles.push(RenderedHandle {
                        handle,
                        position,
                        bounds,
                        connectable,
                        callbacks,
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top(-border)
            .left(-border)
            .right(-border)
            .bottom(-border),
        )
    }
}

/// The built-in `default`, `input`, `output` and `group` node types. Return it from a renderer to
/// change them depending on the state of the node, and use the name of a built-in type for the
/// renderer to change all nodes of that type:
///
/// ```
/// # use gpui::{prelude::*, *};
/// # use gpui_flow::*;
/// fn node(props: NodeProps<SharedString>, _: &mut Window, _: &mut App) -> AnyElement {
///     let selected = props.selected;
///     BuiltInNode::new("default", props)
///         .rounded_lg()
///         .when(selected, |node| node.border_color(rgb(0xff0072)))
///         .into_any_element()
/// }
/// ```
///
/// Children come after the label. Lengths are in flow units. What it sets wins over the
/// [`style`](Node::style) of the node.
#[derive(IntoElement)]
pub struct BuiltInNode<N: NodeData, E: EdgeData = ()> {
    node_type: String,
    props: NodeProps<N, E>,
    style: StyleRefinement,
    handle_style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl<N: NodeData, E: EdgeData> BuiltInNode<N, E> {
    pub fn new(node_type: impl Into<String>, props: NodeProps<N, E>) -> Self {
        Self {
            node_type: node_type.into(),
            style: props.node.style.clone(),
            props,
            handle_style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }

    /// Look of the handles, also in flow units.
    pub fn handle_style(mut self, style: StyleRefinement) -> Self {
        self.handle_style = style;
        self
    }
}

impl<N: NodeData, E: EdgeData> Styled for BuiltInNode<N, E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<N: NodeData, E: EdgeData> ParentElement for BuiltInNode<N, E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl<N: NodeData, E: EdgeData> BuiltInNode<N, E> {
    /// What is drawn: the theme, then the [`style`](Node::style) and what was set on the node.
    pub(crate) fn look(&self) -> StyleRefinement {
        let Self {
            node_type,
            props,
            style,
            ..
        } = self;
        let theme = props.theme;
        let shadow = |color, blur: f32, spread: f32, y: f32| BoxShadow {
            color,
            offset: point(px(0.0), props.px(y)),
            blur_radius: props.px(blur),
            spread_radius: props.px(spread),
            inset: false,
        };
        let is_group = node_type == "group";
        let full_height = props.measured.is_some() || props.node.height.is_some();

        let mut look = StyleRefinement::default()
            .p(props.px(10.0))
            .rounded(theme.node_radius * props.zoom)
            .border(props.px(1.0))
            .border_color(if props.selectable && (props.selected || props.focused) {
                theme.node_selected_border
            } else {
                theme.node_border
            })
            .bg(if is_group {
                theme.node_group
            } else {
                theme.node
            })
            .text_color(theme.node_text)
            .text_size(props.px(12.0))
            .line_height(relative(1.5))
            .text_center()
            // text may wrap differently at other zooms, the size must not change with it
            .w(match (props.measured, props.node.width) {
                (None, None) => props.px(150.0).into(),
                _ => Length::from(relative(1.0)),
            });
        if full_height {
            look = look.h_full();
        }
        if props.selectable && (props.selected || props.focused) {
            look = look.shadow(vec![shadow(theme.node_selected_shadow, 0.0, 0.5, 0.0)]);
        }
        look.refine(&scaled(style, props.zoom));
        if props.measured.is_some() {
            // the measured size already has these
            look = look.size_full();
            look.min_size = Default::default();
            look.max_size = Default::default();
        }
        look
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for BuiltInNode<N, E> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let mut look = self.look();
        let Self {
            node_type,
            props,
            style,
            handle_style,
            children,
        } = self;
        let theme = props.theme;
        let hover_shadow = BoxShadow {
            color: theme.shadow,
            offset: point(px(0.0), props.px(1.0)),
            blur_radius: props.px(4.0),
            spread_radius: props.px(1.0),
            inset: false,
        };
        let is_group = node_type == "group";
        let has_own_shadow = style.box_shadow.is_some();
        let frame = take_frame(&mut look);

        let handle = |r#type, position| {
            let mut handle = props.handle(r#type, position);
            handle.style().refine(&scaled(&handle_style, props.zoom));
            handle
        };
        let target = props.node.target_position.unwrap_or(Position::Top);
        let source = props.node.source_position.unwrap_or(Position::Bottom);
        let mut node = div().id("node").relative();
        node.style().refine(&look);
        node.when(
            props.selectable && !props.selected && !props.focused && !has_own_shadow,
            |this| this.hover(|style| style.shadow(vec![hover_shadow])),
        )
        .child(frame)
        .when(!is_group && node_type != "input", |this| {
            this.child(handle(HandleType::Target, target))
        })
        .when(!is_group, |this| this.children(props.node.data.label()))
        .children(children)
        .when(!is_group && node_type != "output", |this| {
            this.child(handle(HandleType::Source, source))
        })
    }
}
