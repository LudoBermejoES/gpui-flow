use std::rc::Rc;

use gpui::{
    AbsoluteLength, AnyElement, AnyView, App, Context, ElementId, Entity, Role, SharedString,
    StyleRefinement, Window, div, prelude::*, px, svg,
};
use gpui_flow_core::{FitViewOptionsBase, PanelPosition};

use super::Panel;
use crate::{EdgeData, Flow, FlowTheme, NodeData, TransitionOptions};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Orientation {
    Horizontal,
    #[default]
    Vertical,
}

type Callback = Rc<dyn Fn(&mut Window, &mut App)>;
type RenderTooltip = Rc<dyn Fn(SharedString, &mut Window, &mut App) -> AnyView>;
type OnInteractiveChange = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// Buttons to zoom, fit the view and lock the flow.
#[derive(IntoElement)]
pub struct Controls<N: NodeData, E: EdgeData = ()> {
    pub show_zoom: bool,
    pub show_fit_view: bool,
    pub show_interactive: bool,
    pub fit_view_options: FitViewOptionsBase,
    /// `duration`, `ease` and `interpolate` of `fitViewOptions`.
    pub fit_view_transition: TransitionOptions,
    /// Called in addition to the default behavior, like the other callbacks.
    pub on_zoom_in: Option<Callback>,
    pub on_zoom_out: Option<Callback>,
    pub on_fit_view: Option<Callback>,
    pub on_interactive_change: Option<OnInteractiveChange>,
    pub position: PanelPosition,
    pub orientation: Orientation,
    /// Name of the box, instead of that of [`Flow::aria_labels`].
    pub aria_label: Option<SharedString>,
    /// Buttons after the built-in ones.
    pub buttons: Vec<ControlButton>,
    /// Look of all buttons, the look of the box around them is set with the methods of [`Styled`].
    /// For other icons, turn the built-in buttons off and add your own `buttons`.
    pub button_style: StyleRefinement,
    /// Renders the title of a button while it is hovered.
    pub tooltip: Option<RenderTooltip>,
    pub style: StyleRefinement,
    pub flow: Entity<Flow<N, E>>,
}

impl<N: NodeData, E: EdgeData> Controls<N, E> {
    pub fn new(flow: &Entity<Flow<N, E>>) -> Self {
        Self {
            show_zoom: true,
            show_fit_view: true,
            show_interactive: true,
            fit_view_options: FitViewOptionsBase::default(),
            fit_view_transition: TransitionOptions::default(),
            on_zoom_in: None,
            on_zoom_out: None,
            on_fit_view: None,
            on_interactive_change: None,
            position: PanelPosition::BottomLeft,
            orientation: Orientation::default(),
            aria_label: None,
            buttons: Vec::new(),
            button_style: StyleRefinement::default(),
            tooltip: None,
            style: StyleRefinement::default(),
            flow: flow.clone(),
        }
    }
}

impl<N: NodeData, E: EdgeData> Styled for Controls<N, E> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

/// A button in [`Controls::buttons`].
pub struct ControlButton {
    pub id: ElementId,
    /// Tooltip and accessible name.
    pub title: SharedString,
    pub disabled: bool,
    pub on_click: Callback,
    /// Gets the color for the icon.
    pub icon: Rc<dyn Fn(gpui::Hsla) -> AnyElement>,
}

impl ControlButton {
    /// A button of the built-in kind, which updates the flow and then calls `then`.
    fn built_in<N: NodeData, E: EdgeData>(
        id: &'static str,
        title: String,
        icon: &'static [u8],
        flow: &Entity<Flow<N, E>>,
        update: impl Fn(&mut Flow<N, E>, &mut Context<Flow<N, E>>) + 'static,
        then: Option<Callback>,
    ) -> Self {
        let flow = flow.clone();
        Self {
            id: id.into(),
            title: title.into(),
            disabled: false,
            on_click: Rc::new(move |window, cx| {
                flow.update(cx, |flow, cx| update(flow, cx));
                if let Some(then) = &then {
                    then(window, cx);
                }
            }),
            icon: Rc::new(move |color| {
                svg()
                    .data(icon)
                    .size(px(14.0))
                    .text_color(color)
                    .into_any_element()
            }),
        }
    }

    fn element(self, look: &ButtonLook, index: usize, count: usize) -> AnyElement {
        let title = self.title.clone();
        let ButtonLook {
            theme,
            orientation,
            style,
            corners,
            tooltip,
        } = look.clone();
        let last = index + 1 == count;
        let color = style.text.color.unwrap_or(theme.controls_button_text);
        let mut button = div()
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
            });
        // the box cannot clip its children to round corners
        let first = index == 0;
        let (top_right, bottom_left) = match orientation {
            Orientation::Horizontal => (last, first),
            Orientation::Vertical => (first, last),
        };
        let radii = &mut button.style().corner_radii;
        radii.top_left = corners.top_left.filter(|_| first);
        radii.top_right = corners.top_right.filter(|_| top_right);
        radii.bottom_left = corners.bottom_left.filter(|_| bottom_left);
        radii.bottom_right = corners.bottom_right.filter(|_| last);
        button.style().refine(&style);
        button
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
                    .tooltip(move |window, cx| match &tooltip {
                        Some(tooltip) => tooltip(title.clone(), window, cx),
                        None => cx.new(|_| Tooltip(title.clone(), theme)).into(),
                    })
            })
            .into_any_element()
    }
}

#[derive(Clone)]
struct ButtonLook {
    theme: FlowTheme,
    orientation: Orientation,
    style: StyleRefinement,
    /// Of the box around the buttons.
    corners: gpui::CornersRefinement<AbsoluteLength>,
    tooltip: Option<RenderTooltip>,
}

struct Tooltip(SharedString, FlowTheme);

impl Render for Tooltip {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .px_1p5()
            .py_0p5()
            .rounded_sm()
            .bg(self.1.tooltip)
            .text_color(self.1.tooltip_text)
            .text_xs()
            .child(self.0.clone())
    }
}

const PLUS: &[u8] = include_bytes!("../../icons/plus.svg");
const MINUS: &[u8] = include_bytes!("../../icons/minus.svg");
const FIT_VIEW: &[u8] = include_bytes!("../../icons/maximize.svg");
const LOCK: &[u8] = include_bytes!("../../icons/lock.svg");
const UNLOCK: &[u8] = include_bytes!("../../icons/lock-open.svg");

impl<N: NodeData, E: EdgeData> RenderOnce for Controls<N, E> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let flow = self.flow.read(cx);
        let labels = flow.aria_labels();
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
                    labels.controls_zoom_in_aria_label,
                    PLUS,
                    &self.flow,
                    |flow, cx| flow.zoom_in(TransitionOptions::default(), cx).detach(),
                    self.on_zoom_in,
                )
            });
            buttons.push(ControlButton {
                disabled: zoom <= props.min_zoom,
                ..ControlButton::built_in(
                    "Zoom Out",
                    labels.controls_zoom_out_aria_label,
                    MINUS,
                    &self.flow,
                    |flow, cx| flow.zoom_out(TransitionOptions::default(), cx).detach(),
                    self.on_zoom_out,
                )
            });
        }
        if self.show_fit_view {
            let options = self.fit_view_options;
            let transition = self.fit_view_transition;
            buttons.push(ControlButton::built_in(
                "Fit View",
                labels.controls_fit_view_aria_label,
                FIT_VIEW,
                &self.flow,
                move |flow, cx| flow.fit_view(options.clone(), transition, cx).detach(),
                self.on_fit_view,
            ));
        }
        if self.show_interactive {
            let on_change = self.on_interactive_change;
            buttons.push(ControlButton::built_in(
                "Toggle Interactivity",
                labels.controls_interactive_aria_label,
                if interactive { UNLOCK } else { LOCK },
                &self.flow,
                move |flow, cx| {
                    flow.props.nodes_draggable = !interactive;
                    flow.props.nodes_connectable = !interactive;
                    flow.props.elements_selectable = !interactive;
                    cx.notify();
                },
                on_change.map(|on_change| -> Callback {
                    Rc::new(move |window, cx| on_change(!interactive, window, cx))
                }),
            ));
        }
        buttons.extend(self.buttons);

        let orientation = self.orientation;
        let mut style = StyleRefinement::default().rounded(theme.panel_radius);
        style.refine(&self.style);
        let look = ButtonLook {
            theme,
            orientation,
            style: self.button_style,
            corners: style.corner_radii.clone(),
            tooltip: self.tooltip,
        };
        let count = buttons.len();
        let buttons = buttons
            .into_iter()
            .enumerate()
            .map(|(index, button)| button.element(&look, index, count));
        let mut panel = Panel::new(self.position);
        // the panel already has a margin, the box would add its own to it
        panel.style().margin = std::mem::take(&mut style.margin);
        let mut controls = div()
            .id("controls")
            .role(Role::Toolbar)
            .aria_label(
                self.aria_label
                    .unwrap_or_else(|| labels.controls_aria_label.into()),
            )
            .flex()
            .when(orientation == Orientation::Vertical, |this| this.flex_col())
            .shadow(vec![gpui::BoxShadow {
                color: theme.shadow,
                offset: gpui::Point::default(),
                blur_radius: px(2.0),
                spread_radius: px(1.0),
                inset: false,
            }]);
        controls.style().refine(&style);
        panel.child(controls.children(buttons))
    }
}
