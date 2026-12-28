use std::rc::Rc;

use gpui::{
    AnyElement, App, CursorStyle, DispatchPhase, ElementId, Entity, Hitbox, HitboxBehavior, Hsla,
    MouseButton, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, StyleRefinement,
    TouchDragEvent, TouchPhase, Window, canvas, div, prelude::*, px,
};
use gpui_flow_core::{
    ControlPosition, DimensionChange, Dimensions, NodeChange, ResizeBoundaries,
    ResizeControlDirection, ResizeControlVariant, ResizeParams, ResizerOptions,
    XY_RESIZER_HANDLE_POSITIONS, XY_RESIZER_LINE_POSITIONS, XYPosition, XYResizer,
    get_control_direction, get_resize_node_changes,
};

use crate::{EdgeData, Flow, NodeData, handle::node_rect, interaction::past_slop};

/// Called when a resize starts and ends.
pub type OnResizeParams = Rc<dyn Fn(ResizeParams, &mut Window, &mut App)>;
/// Also gets the direction on both axes: 1 grows, -1 shrinks.
pub type OnResize = Rc<dyn Fn(ResizeParams, [i8; 2], &mut Window, &mut App)>;
pub type ShouldResize = Rc<dyn Fn(ResizeParams, [i8; 2]) -> bool>;

/// Lines and handles around a node to resize it.
///
/// It is not a child of the node, it goes into a
/// [`LayerPosition::Foreground`](crate::LayerPosition::Foreground) layer.
#[derive(IntoElement)]
pub struct NodeResizer<N: NodeData, E: EdgeData = ()> {
    pub is_visible: bool,
    /// Color of lines and handles.
    pub color: Option<Hsla>,
    pub handle_style: StyleRefinement,
    pub line_style: StyleRefinement,
    pub boundaries: ResizeBoundaries,
    pub keep_aspect_ratio: bool,
    /// Keeps handles at least at their original size when zoomed out.
    pub auto_scale: bool,
    pub should_resize: Option<ShouldResize>,
    pub on_resize_start: Option<OnResizeParams>,
    pub on_resize: Option<OnResize>,
    pub on_resize_end: Option<OnResizeParams>,
    pub node_id: String,
    pub flow: Entity<Flow<N, E>>,
}

impl<N: NodeData, E: EdgeData> NodeResizer<N, E> {
    pub fn new(flow: &Entity<Flow<N, E>>, node_id: impl Into<String>) -> Self {
        Self {
            is_visible: true,
            color: None,
            handle_style: StyleRefinement::default(),
            line_style: StyleRefinement::default(),
            boundaries: ResizeBoundaries::default(),
            keep_aspect_ratio: false,
            auto_scale: true,
            should_resize: None,
            on_resize_start: None,
            on_resize: None,
            on_resize_end: None,
            node_id: node_id.into(),
            flow: flow.clone(),
        }
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for NodeResizer<N, E> {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let control = |variant, position| NodeResizeControl {
            position,
            variant,
            color: self.color,
            boundaries: self.boundaries,
            keep_aspect_ratio: self.keep_aspect_ratio,
            auto_scale: self.auto_scale,
            should_resize: self.should_resize.clone(),
            on_resize_start: self.on_resize_start.clone(),
            on_resize: self.on_resize.clone(),
            on_resize_end: self.on_resize_end.clone(),
            style: match variant {
                ResizeControlVariant::Handle => self.handle_style.clone(),
                ResizeControlVariant::Line => self.line_style.clone(),
            },
            ..NodeResizeControl::new(&self.flow, self.node_id.clone())
        };
        let lines = XY_RESIZER_LINE_POSITIONS.map(|at| control(ResizeControlVariant::Line, at));
        let handles =
            XY_RESIZER_HANDLE_POSITIONS.map(|at| control(ResizeControlVariant::Handle, at));
        div().when(self.is_visible, |this| {
            this.children(lines).children(handles)
        })
    }
}

/// A single control, which can have children such as an icon.
#[derive(IntoElement)]
pub struct NodeResizeControl<N: NodeData, E: EdgeData = ()> {
    /// Set it to a side, e.g. `right`, when changing `variant` to a line.
    pub position: ControlPosition,
    pub variant: ResizeControlVariant,
    pub resize_direction: Option<ResizeControlDirection>,
    pub color: Option<Hsla>,
    pub boundaries: ResizeBoundaries,
    pub keep_aspect_ratio: bool,
    pub auto_scale: bool,
    pub should_resize: Option<ShouldResize>,
    pub on_resize_start: Option<OnResizeParams>,
    pub on_resize: Option<OnResize>,
    pub on_resize_end: Option<OnResizeParams>,
    pub children: Vec<AnyElement>,
    pub node_id: String,
    pub flow: Entity<Flow<N, E>>,
    pub style: StyleRefinement,
}

impl<N: NodeData, E: EdgeData> NodeResizeControl<N, E> {
    pub fn new(flow: &Entity<Flow<N, E>>, node_id: impl Into<String>) -> Self {
        Self {
            position: ControlPosition::BottomRight,
            variant: ResizeControlVariant::Handle,
            resize_direction: None,
            color: None,
            boundaries: ResizeBoundaries::default(),
            keep_aspect_ratio: false,
            auto_scale: true,
            should_resize: None,
            on_resize_start: None,
            on_resize: None,
            on_resize_end: None,
            children: Vec::new(),
            node_id: node_id.into(),
            flow: flow.clone(),
            style: StyleRefinement::default(),
        }
    }
}

impl<N: NodeData, E: EdgeData> ParentElement for NodeResizeControl<N, E> {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl<N: NodeData, E: EdgeData> Styled for NodeResizeControl<N, E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<N: NodeData, E: EdgeData> RenderOnce for NodeResizeControl<N, E> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = format!(
            "resize-{}-{:?}-{:?}",
            self.node_id, self.variant, self.position
        );
        let id = ElementId::from(SharedString::from(id));
        let resizer = window.use_keyed_state(id.clone(), cx, |_, _| None::<XYResizer>);

        let flow = self.flow.read(cx);
        let Some(node) = flow.node_lookup().get(&self.node_id) else {
            return div().into_any_element();
        };
        let viewport = flow.viewport();
        let rect = node_rect(node);
        let theme = flow.props.theme;
        let color = self.color.unwrap_or(theme.resize_control);
        let scaled = |length: f64| px((length * viewport.zoom) as f32);
        let left = scaled(rect.x) + px(viewport.x as f32);
        let top = scaled(rect.y) + px(viewport.y as f32);
        let (width, height) = (scaled(rect.width), scaled(rect.height));

        let control = get_control_direction(self.position);
        let along = |applies: bool, at_start: bool, length: Pixels| match (applies, at_start) {
            (true, true) => px(0.0),
            (true, false) => length,
            (false, _) => length / 2.0,
        };
        let center_x = left + along(control.is_horizontal, control.affects_x, width);
        let center_y = top + along(control.is_vertical, control.affects_y, height);
        let mut diagonals = [
            CursorStyle::ResizeUpLeftDownRight,
            CursorStyle::ResizeUpRightDownLeft,
        ];
        // gpui_platform_web 0.3.0 maps these two to each other's CSS cursor
        if cfg!(target_family = "wasm") {
            diagonals.reverse();
        }
        let cursor = match (control.is_horizontal, control.is_vertical) {
            (true, false) => CursorStyle::ResizeLeftRight,
            (false, _) => CursorStyle::ResizeUpDown,
            _ if control.affects_x == control.affects_y => diagonals[0],
            _ => diagonals[1],
        };

        let mut element = div().id(id.clone()).occlude().cursor(cursor);
        element = match self.variant {
            ResizeControlVariant::Handle => {
                let zoom = viewport.zoom as f32;
                let scale = if self.auto_scale { zoom.max(1.0) } else { zoom };
                let size = px(5.0 * scale);
                element
                    .flex_none()
                    .size(size)
                    .border(px(scale))
                    .border_color(theme.resize_control_border)
                    .rounded(px(scale))
                    .bg(color)
            }
            ResizeControlVariant::Line => {
                let line = scaled(1.0).max(px(1.0));
                let element = element.absolute().bg(color);
                if control.is_horizontal {
                    element
                        .left(center_x - line / 2.0)
                        .top(top)
                        .w(line)
                        .h(height)
                } else {
                    element
                        .left(left)
                        .top(center_y - line / 2.0)
                        .w(width)
                        .h(line)
                }
            }
        };
        element.style().refine(&self.style);
        // the hitbox of a finger reaches over the border, which the canvas does not cover
        let border = element.style().border_widths.top;
        let held = window.use_keyed_state((id, "finger"), cx, |_, _| None);

        let this = Rc::new(Actions {
            options: ResizerOptions {
                position: self.position,
                boundaries: self.boundaries,
                keep_aspect_ratio: self.keep_aspect_ratio,
                resize_direction: self.resize_direction,
            },
            should_resize: self.should_resize,
            on_resize_start: self.on_resize_start,
            on_resize: self.on_resize,
            on_resize_end: self.on_resize_end,
            node_id: self.node_id,
            flow: self.flow,
            resizer,
        });
        let start = this.clone();
        let is_handle = self.variant == ResizeControlVariant::Handle;
        let element = element
            .on_mouse_down(MouseButton::Left, move |event, window, cx| {
                cx.stop_propagation();
                start.start(event.position, window, cx);
            })
            .children(self.children)
            .child(
                canvas(
                    move |bounds, window, _| {
                        let border =
                            border.map_or(px(0.0), |width| width.to_pixels(window.rem_size()));
                        window.insert_hitbox(bounds.dilate(border), HitboxBehavior::Normal)
                    },
                    move |_, hitbox, window, cx| {
                        if this.resizer.read(cx).is_some() {
                            window.set_window_cursor_style(cursor);
                        }
                        this.clone().listen(window);
                        this.listen_to_finger(hitbox, held, window);
                    },
                )
                .absolute()
                .inset_0(),
            );
        if !is_handle {
            return element.into_any_element();
        }
        // centered at any size
        div()
            .absolute()
            .left(center_x)
            .top(center_y)
            .size_0()
            .flex()
            .items_center()
            .justify_center()
            .child(element)
            .into_any_element()
    }
}

/// What a control does with the pointer.
struct Actions<N: NodeData, E: EdgeData> {
    options: ResizerOptions,
    should_resize: Option<ShouldResize>,
    on_resize_start: Option<OnResizeParams>,
    on_resize: Option<OnResize>,
    on_resize_end: Option<OnResizeParams>,
    node_id: String,
    flow: Entity<Flow<N, E>>,
    /// The running resize.
    resizer: Entity<Option<XYResizer>>,
}

impl<N: NodeData, E: EdgeData> Actions<N, E> {
    /// `getPointerPosition`
    fn pointer(&self, position: Point<Pixels>, cx: &App) -> XYPosition {
        self.flow.read(cx).screen_to_flow_position(position)
    }

    fn start(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let pointer = self.pointer(position, cx);
        let flow = self.flow.read(cx);
        let Some(resizer) = XYResizer::start(
            &self.node_id,
            self.options,
            flow.node_lookup(),
            flow.props.node_origin,
            pointer,
        ) else {
            return;
        };
        let params = resizer.params();
        self.resizer.write(cx, Some(resizer));
        if let Some(on_resize_start) = &self.on_resize_start {
            on_resize_start(params, window, cx);
        }
    }

    fn drag(&self, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
        let Some(mut resizer) = self.resizer.read(cx).clone() else {
            return;
        };
        let mut direction = [0, 0];
        let change = resizer.drag(self.pointer(position, cx), |params, towards| {
            direction = towards;
            self.should_resize
                .as_ref()
                .is_none_or(|should_resize| should_resize(params, towards))
        });
        let Some(change) = change else {
            return;
        };
        let params = resizer.params();
        self.resizer.write(cx, Some(resizer));
        if let Some(on_resize) = &self.on_resize {
            on_resize(params, direction, window, cx);
        }
        self.flow.update(cx, |flow, cx| {
            let changes = get_resize_node_changes(
                &self.node_id,
                change,
                self.options.resize_direction,
                &flow.node_lookup,
                &flow.parent_lookup,
                flow.props.node_origin,
            );
            flow.emit_node_changes(changes, cx);
        });
    }

    fn end(&self, window: &mut Window, cx: &mut App) {
        let Some(resizer) = self.resizer.update(cx, |resizer, _| resizer.take()) else {
            return;
        };
        let params = resizer.params();
        if let Some(on_resize_end) = &self.on_resize_end {
            on_resize_end(params, window, cx);
        }
        let change = NodeChange::Dimensions(DimensionChange {
            id: self.node_id.clone(),
            resizing: Some(false),
            dimensions: Some(Dimensions {
                width: params.width,
                height: params.height,
            }),
            set_attributes: None,
        });
        self.flow
            .update(cx, |flow, cx| flow.emit_node_changes(vec![change], cx));
    }

    /// Captured, because the pointer leaves the control while resizing.
    fn listen(self: Rc<Self>, window: &mut Window) {
        let this = self.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.pressed_button == Some(MouseButton::Left) {
                this.drag(event.position, window, cx);
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                self.end(window, cx);
            }
        });
    }
    /// xyresizer takes touches through d3-drag, which ends a cancelled one too. `held` is where the
    /// finger went down, while it has not left the touch slop.
    fn listen_to_finger(
        self: Rc<Self>,
        hitbox: Hitbox,
        held: Entity<Option<Point<Pixels>>>,
        window: &mut Window,
    ) {
        window.on_mouse_event(
            move |event: &TouchDragEvent, phase, window, cx| match event.phase {
                TouchPhase::Started => {
                    if phase == DispatchPhase::Bubble
                        && !window.default_prevented()
                        && hitbox.is_hovered(window)
                    {
                        window.prevent_default();
                        held.write(cx, Some(event.position));
                        self.start(event.position, window, cx);
                    }
                }
                _ if phase != DispatchPhase::Capture => {}
                TouchPhase::Moved => {
                    if held
                        .read(cx)
                        .is_none_or(|start| past_slop(start, event.position))
                    {
                        held.write(cx, None);
                        self.drag(event.position, window, cx);
                    }
                }
                TouchPhase::Ended | TouchPhase::Cancelled => self.end(window, cx),
            },
        );
    }
}
