//! A flow that follows the theme of its app. The app only maps its own theme to `ThemeTokens`, no
//! node or edge has a color of its own.
//!
//! `cargo run -p gpui-flow --example themes`

use std::rc::Rc;

use gpui::{
    App, Context, Entity, Focusable, Global, Hsla, SharedString, Window, WindowOptions, div,
    prelude::*, px, rgb,
};
use gpui_flow::{
    Background, Controls, Edge, EdgeMarker, EdgeMarkerType, FlowTheme, LayerPosition, MarkerType,
    MiniMap, Node, NodeResizer, ReactFlow, ReactFlowProps, ThemeTokens, XYPosition,
};

/// The theme of the app, with the names the app chose.
#[derive(Clone, Copy, PartialEq)]
struct AppTheme {
    name: &'static str,
    editor_background: u32,
    panel_background: u32,
    border: u32,
    foreground: u32,
    comment: u32,
    primary: u32,
}

impl Global for AppTheme {}

const THEMES: [AppTheme; 5] = [
    AppTheme {
        name: "Solarized Light",
        editor_background: 0xfdf6e3,
        panel_background: 0xeee8d5,
        border: 0x93a1a1,
        foreground: 0x586e75,
        comment: 0x839496,
        primary: 0x268bd2,
    },
    AppTheme {
        name: "Solarized Dark",
        editor_background: 0x002b36,
        panel_background: 0x073642,
        border: 0x586e75,
        foreground: 0x93a1a1,
        comment: 0x839496,
        primary: 0x268bd2,
    },
    AppTheme {
        name: "Dracula",
        editor_background: 0x282a36,
        panel_background: 0x343746,
        border: 0x6272a4,
        foreground: 0xf8f8f2,
        comment: 0x8494c6,
        primary: 0xff79c6,
    },
    AppTheme {
        name: "Nord",
        editor_background: 0x2e3440,
        panel_background: 0x3b4252,
        border: 0x616e88,
        foreground: 0xe5e9f0,
        comment: 0x8995ad,
        primary: 0x88c0d0,
    },
    AppTheme {
        name: "Gruvbox Light",
        editor_background: 0xfbf1c7,
        panel_background: 0xebdbb2,
        border: 0xa89984,
        foreground: 0x3c3836,
        comment: 0x7c6f64,
        primary: 0xaf3a03,
    },
];

/// All that an app has to write.
impl From<AppTheme> for FlowTheme {
    fn from(theme: AppTheme) -> Self {
        let color = |hex| Hsla::from(rgb(hex));
        ThemeTokens {
            background: color(theme.editor_background),
            surface: color(theme.panel_background),
            border: color(theme.border),
            text: color(theme.foreground),
            muted: color(theme.comment),
            accent: color(theme.primary),
            radius: px(6.0),
        }
        .into()
    }
}

struct Themes {
    flow: Entity<ReactFlow<SharedString>>,
}

impl Themes {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let node = |id: &str, r#type: &str, x, y, label: &'static str| Node {
            r#type: Some(r#type.into()),
            ..Node::new(id, XYPosition { x, y }, label.into())
        };
        let edge = |source: &str, target: &str, label: Option<&str>| Edge {
            label: label.map(Into::into),
            marker_end: Some(EdgeMarkerType::Marker(EdgeMarker {
                width: Some(20.0),
                height: Some(20.0),
                ..EdgeMarker::new(MarkerType::ArrowClosed)
            })),
            ..Edge::new(format!("{source}-{target}"), source, target)
        };
        let props = ReactFlowProps {
            theme: (*cx.global::<AppTheme>()).into(),
            default_nodes: Some(vec![
                node("theme", "input", 200.0, 0.0, "Theme of the app"),
                node("tokens", "default", 200.0, 100.0, "ThemeTokens"),
                Node {
                    selected: Some(true),
                    ..node("nodes", "default", 0.0, 220.0, "Selected node")
                },
                node("edges", "output", 200.0, 220.0, "Edges and labels"),
                Node {
                    width: Some(150.0),
                    height: Some(50.0),
                    ..node("resizer", "output", 400.0, 220.0, "Resizer")
                },
            ]),
            default_edges: Some(vec![
                edge("theme", "tokens", Some("From")),
                Edge {
                    selected: Some(true),
                    ..edge("tokens", "nodes", None)
                },
                edge("tokens", "edges", Some("label")),
                Edge {
                    animated: Some(true),
                    ..edge("tokens", "resizer", None)
                },
            ]),
            layers: vec![
                (
                    LayerPosition::Background,
                    Rc::new(|flow, _, cx| Background::new(flow, cx).into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| NodeResizer::new(flow, "resizer").into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| Controls::new(flow).into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| MiniMap::new(flow).into_any_element()),
                ),
            ],
            fit_view: true,
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        cx.observe_global::<AppTheme>(|this, cx| {
            let theme = *cx.global::<AppTheme>();
            this.flow.update(cx, |flow, cx| {
                flow.props.theme = theme.into();
                cx.notify();
            });
            cx.notify();
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

impl Render for Themes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let current = *cx.global::<AppTheme>();
        let buttons = THEMES.map(|theme| {
            div()
                .id(theme.name)
                .px_3()
                .py_1()
                .rounded_md()
                .border_1()
                .border_color(rgb(if theme == current {
                    theme.primary
                } else {
                    current.border
                }))
                .cursor_pointer()
                .child(theme.name)
                .on_click(move |_, _, cx| cx.set_global(theme))
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .text_sm()
            .text_color(rgb(current.foreground))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .p_2()
                    .bg(rgb(current.panel_background))
                    .children(buttons),
            )
            .child(div().flex_1().min_h_0().child(self.flow.clone()))
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.set_global(THEMES[0]);
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Themes::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}
