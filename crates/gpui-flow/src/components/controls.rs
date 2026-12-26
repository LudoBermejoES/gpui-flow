use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, ElementId, Entity, Role, SharedString, Window, div, prelude::*, px,
    svg,
};
use gpui_flow_core::{FitViewOptionsBase, PanelPosition};

use super::Panel;
use crate::{EdgeData, FlowTheme, NodeData, ReactFlow, TransitionOptions};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    #[default]
    Vertical,
}

/// `<Controls />`: buttons to zoom, fit the view and lock the flow.
#[derive(IntoElement)]
pub struct Controls<N: NodeData, E: EdgeData = ()> {
    pub show_zoom: bool,
    pub show_fit_view: bool,
    pub show_interactive: bool,
    pub fit_view_options: FitViewOptionsBase,
    /// Called in addition to the default behavior, like the other callbacks.
    pub on_zoom_in: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    pub on_zoom_out: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    pub on_fit_view: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    pub on_interactive_change: Option<Rc<dyn Fn(bool, &mut Window, &mut App)>>,
    pub position: PanelPosition,
    pub orientation: Orientation,
    pub aria_label: SharedString,
    /// Buttons after the built-in ones, `children` upstream.
    pub buttons: Vec<ControlButton>,
    flow: Entity<ReactFlow<N, E>>,
}

impl<N: NodeData, E: EdgeData> Controls<N, E> {
    pub fn new(flow: &Entity<ReactFlow<N, E>>) -> Self {
        Self {
            show_zoom: true,
            show_fit_view: true,
            show_interactive: true,
            fit_view_options: FitViewOptionsBase::default(),
            on_zoom_in: None,
            on_zoom_out: None,
            on_fit_view: None,
            on_interactive_change: None,
            position: PanelPosition::BottomLeft,
            orientation: Orientation::default(),
            aria_label: "Control Panel".into(),
            buttons: Vec::new(),
            flow: flow.clone(),
        }
    }
}

/// `<ControlButton />`: a button in [`Controls::buttons`].
pub struct ControlButton {
    pub id: ElementId,
    /// Tooltip and accessible name.
    pub title: SharedString,
    pub disabled: bool,
    pub on_click: Rc<dyn Fn(&mut Window, &mut App)>,
    /// Gets the color for the icon.
    pub icon: Rc<dyn Fn(gpui::Hsla) -> AnyElement>,
}

impl ControlButton {
    /// A button of the built-in kind, which updates the flow and then calls `then`.
    fn built_in<N: NodeData, E: EdgeData>(
        title: &'static str,
        icon: Icon,
        flow: &Entity<ReactFlow<N, E>>,
        update: impl Fn(&mut ReactFlow<N, E>, &mut Context<ReactFlow<N, E>>) + 'static,
        then: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
    ) -> Self {
        let flow = flow.clone();
        Self {
            id: title.into(),
            title: title.into(),
            disabled: false,
            on_click: Rc::new(move |window, cx| {
                flow.update(cx, |flow, cx| update(flow, cx));
                if let Some(then) = &then {
                    then(window, cx);
                }
            }),
            icon: Rc::new(move |color| icon.element(color)),
        }
    }

    fn element(self, theme: FlowTheme, orientation: Orientation, last: bool) -> AnyElement {
        let title = self.title.clone();
        let color = theme.controls_button_text;
        div()
            .id(self.id)
            .role(Role::Button)
            .aria_label(self.title)
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.0))
            .bg(theme.controls_button)
            .border_color(theme.controls_button_border)
            .when(!last, |this| match orientation {
                Orientation::Horizontal => this.border_r_1(),
                Orientation::Vertical => this.border_b_1(),
            })
            .child((self.icon)(if self.disabled {
                color.opacity(0.4)
            } else {
                color
            }))
            .when(!self.disabled, |this| {
                let on_click = self.on_click;
                this.cursor_pointer()
                    .hover(|style| style.bg(theme.controls_button_hover))
                    .on_click(move |_, window, cx| on_click(window, cx))
                    .tooltip(move |_, cx| cx.new(|_| Tooltip(title.clone())).into())
            })
            .into_any_element()
    }
}

struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_1p5()
            .py_0p5()
            .rounded_sm()
            .bg(gpui::rgb(0x333333))
            .text_color(gpui::white())
            .text_xs()
            .child(self.0.clone())
    }
}

#[derive(Clone, Copy)]
enum Icon {
    Plus,
    Minus,
    FitView,
    Lock,
    Unlock,
}

impl Icon {
    fn element(self, color: gpui::Hsla) -> AnyElement {
        let (width, height, path) = match self {
            Icon::Plus => (32.0, 32.0, PLUS),
            Icon::Minus => (32.0, 5.0, MINUS),
            Icon::FitView => (32.0, 30.0, FIT_VIEW),
            Icon::Lock => (25.0, 32.0, LOCK),
            Icon::Unlock => (25.0, 32.0, UNLOCK),
        };
        let scale = 12.0 / f32::max(width, height);
        let data = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}"><path d="{path}"/></svg>"#
        );
        svg()
            .data(data.as_bytes())
            .w(px(width * scale))
            .h(px(height * scale))
            .text_color(color)
            .into_any_element()
    }
}

const PLUS: &str = "M32 18.133H18.133V32h-4.266V18.133H0v-4.266h13.867V0h4.266v13.867H32z";
const MINUS: &str = "M0 0h32v4.2H0z";
const FIT_VIEW: &str = "M3.692 4.63c0-.53.4-.938.939-.938h5.215V0H4.708C2.13 0 0 2.054 0 4.63v5.216h3.692V4.631zM27.354 0h-5.2v3.692h5.17c.53 0 .984.4.984.939v5.215H32V4.631A4.624 4.624 0 0027.354 0zm.954 24.83c0 .532-.4.94-.939.94h-5.215v3.768h5.215c2.577 0 4.631-2.13 4.631-4.707v-5.139h-3.692v5.139zm-23.677.94c-.531 0-.939-.4-.939-.94v-5.138H0v5.139c0 2.577 2.13 4.707 4.708 4.707h5.138V25.77H4.631z";
const LOCK: &str = "M21.333 10.667H19.81V7.619C19.81 3.429 16.38 0 12.19 0 8 0 4.571 3.429 4.571 7.619v3.048H3.048A3.056 3.056 0 000 13.714v15.238A3.056 3.056 0 003.048 32h18.285a3.056 3.056 0 003.048-3.048V13.714a3.056 3.056 0 00-3.048-3.047zM12.19 24.533a3.056 3.056 0 01-3.047-3.047 3.056 3.056 0 013.047-3.048 3.056 3.056 0 013.048 3.048 3.056 3.056 0 01-3.048 3.047zm4.724-13.866H7.467V7.619c0-2.59 2.133-4.724 4.723-4.724 2.591 0 4.724 2.133 4.724 4.724v3.048z";
const UNLOCK: &str = "M21.333 10.667H19.81V7.619C19.81 3.429 16.38 0 12.19 0c-4.114 1.828-1.37 2.133.305 2.438 1.676.305 4.42 2.59 4.42 5.181v3.048H3.047A3.056 3.056 0 000 13.714v15.238A3.056 3.056 0 003.048 32h18.285a3.056 3.056 0 003.048-3.048V13.714a3.056 3.056 0 00-3.048-3.047zM12.19 24.533a3.056 3.056 0 01-3.047-3.047 3.056 3.056 0 013.047-3.048 3.056 3.056 0 013.048 3.048 3.056 3.056 0 01-3.048 3.047z";

impl<N: NodeData, E: EdgeData> RenderOnce for Controls<N, E> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let flow = self.flow.read(cx);
        let props = &flow.props;
        let theme = props.theme;
        let zoom = flow.viewport().zoom;
        let interactive =
            props.nodes_draggable || props.nodes_connectable || props.elements_selectable;

        let mut buttons = Vec::new();
        if self.show_zoom {
            buttons.push(ControlButton {
                disabled: zoom >= props.max_zoom,
                ..ControlButton::built_in(
                    "Zoom In",
                    Icon::Plus,
                    &self.flow,
                    |flow, cx| flow.zoom_in(TransitionOptions::default(), cx),
                    self.on_zoom_in,
                )
            });
            buttons.push(ControlButton {
                disabled: zoom <= props.min_zoom,
                ..ControlButton::built_in(
                    "Zoom Out",
                    Icon::Minus,
                    &self.flow,
                    |flow, cx| flow.zoom_out(TransitionOptions::default(), cx),
                    self.on_zoom_out,
                )
            });
        }
        if self.show_fit_view {
            let options = self.fit_view_options;
            buttons.push(ControlButton::built_in(
                "Fit View",
                Icon::FitView,
                &self.flow,
                move |flow, cx| flow.fit_view(options.clone(), TransitionOptions::default(), cx),
                self.on_fit_view,
            ));
        }
        if self.show_interactive {
            let on_change = self.on_interactive_change;
            buttons.push(ControlButton::built_in(
                "Toggle Interactivity",
                if interactive {
                    Icon::Unlock
                } else {
                    Icon::Lock
                },
                &self.flow,
                move |flow, cx| {
                    flow.props.nodes_draggable = !interactive;
                    flow.props.nodes_connectable = !interactive;
                    flow.props.elements_selectable = !interactive;
                    cx.notify();
                },
                on_change.map(|on_change| -> Rc<dyn Fn(&mut Window, &mut App)> {
                    Rc::new(move |window, cx| on_change(!interactive, window, cx))
                }),
            ));
        }
        buttons.extend(self.buttons);

        let last = buttons.len().saturating_sub(1);
        let orientation = self.orientation;
        let buttons = buttons
            .into_iter()
            .enumerate()
            .map(|(index, button)| button.element(theme, orientation, index == last));
        Panel::new(self.position).child(
            div()
                .id("controls")
                .role(Role::Toolbar)
                .aria_label(self.aria_label)
                .flex()
                .when(orientation == Orientation::Vertical, |this| this.flex_col())
                .shadow(vec![gpui::BoxShadow {
                    color: gpui::black().opacity(0.08),
                    offset: gpui::Point::default(),
                    blur_radius: px(2.0),
                    spread_radius: px(1.0),
                    inset: false,
                }])
                .children(buttons),
        )
    }
}
