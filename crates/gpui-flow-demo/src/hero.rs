//! The flow at the top of the landing page. It draws the CI of this repository, and has the theme
//! that is chosen on the page.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui::{
    AnyElement, App, AsyncApp, Context, Entity, Global, Hsla, Window, WindowOptions, div,
    prelude::*, px, rgb, svg,
};
use gpui_flow::{
    Background, Controls, Edge, FitViewOptionsBase, Flow, FlowProps, FlowTheme, HandleType,
    LayerPosition, NodeData, NodeProps, Padding, PaddingWithUnit, PanelPosition, Position,
    ThemeTokens, TransitionOptions, XYPosition,
};
use wasm_bindgen::prelude::wasm_bindgen;

type Node = gpui_flow::Node<Job>;

const NODE_WIDTH: f32 = 180.0;
const STEP_DURATION: Duration = Duration::from_millis(1400);
/// Steps of a run after the last job, in which nothing changes.
const REST: usize = 2;

#[derive(Clone, Debug)]
struct Job {
    icon: &'static [u8],
    name: &'static str,
    detail: &'static str,
    /// The step of the run in which it runs.
    step: usize,
    /// The current step of the run.
    now: usize,
}

impl NodeData for Job {}

/// What the page tells the flow.
#[derive(Clone, Copy)]
struct Page {
    theme: ThemeTokens,
    /// Whether the flow is on the screen and may move.
    playing: bool,
}

impl Global for Page {}

thread_local! {
    static APP: RefCell<Option<AsyncApp>> = const { RefCell::new(None) };
    /// The page can call before the app has started.
    static PAGE: Cell<Option<Page>> = const { Cell::new(None) };
}

fn update_page(update: impl FnOnce(&mut Page)) {
    let mut page = PAGE.get().unwrap_or(Page {
        theme: tokens([0xfafafa, 0xffffff, 0xc9c9ca, 0x242529, 0x6b6c72, 0x4a66d6]),
        playing: false,
    });
    update(&mut page);
    PAGE.set(Some(page));
    APP.with_borrow_mut(|app| {
        if let Some(app) = app {
            app.update(|cx| cx.set_global(page));
        }
    });
}

#[wasm_bindgen]
extern "C" {
    /// Tells page.js to show the canvas.
    #[wasm_bindgen(js_name = flowDrawn)]
    fn flow_drawn();
}

/// Called by page.js with colors like `0xfafafa`.
#[wasm_bindgen]
pub fn set_theme(background: u32, surface: u32, border: u32, text: u32, muted: u32, accent: u32) {
    update_page(|page| page.theme = tokens([background, surface, border, text, muted, accent]));
}

/// Called by page.js when the flow scrolls into view or out of it.
#[wasm_bindgen]
pub fn set_playing(playing: bool) {
    update_page(|page| page.playing = playing);
}

fn tokens(colors: [u32; 6]) -> ThemeTokens {
    let [background, surface, border, text, muted, accent] =
        colors.map(|color| Hsla::from(rgb(color)));
    ThemeTokens {
        background,
        surface,
        border,
        text,
        muted,
        accent,
        radius: px(6.0),
    }
}

fn fit_view_options() -> FitViewOptionsBase {
    // the same place as the picture in page.css that is there until the flow is
    FitViewOptionsBase {
        padding: Some(Padding::All(PaddingWithUnit::Px(48.0))),
        max_zoom: Some(1.3),
        ..FitViewOptionsBase::default()
    }
}

struct Hero {
    flow: Entity<Flow<Job>>,
}

impl Hero {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let node = |id: &str, x, y, step, icon, name, detail| Node {
            r#type: Some("job".into()),
            ..Node::new(
                id,
                XYPosition { x, y },
                Job {
                    icon,
                    name,
                    detail,
                    step,
                    now: 0,
                },
            )
        };
        let edge =
            |source: &str, target: &str| Edge::new(format!("{source}-{target}"), source, target);
        let props = FlowProps {
            theme: cx.global::<Page>().theme.into(),
            default_nodes: Some(vec![
                node(
                    "push",
                    120.0,
                    0.0,
                    0,
                    include_bytes!("../../gpui-flow/icons/git-merge.svg").as_slice(),
                    "Merge to main",
                    "A pull request lands",
                ),
                node(
                    "fmt",
                    0.0,
                    120.0,
                    1,
                    include_bytes!("../../gpui-flow/icons/braces.svg"),
                    "Format",
                    "cargo fmt --check",
                ),
                node(
                    "test",
                    240.0,
                    120.0,
                    1,
                    include_bytes!("../../gpui-flow/icons/flask-conical.svg"),
                    "Test",
                    "Three platforms",
                ),
                node(
                    "build",
                    120.0,
                    240.0,
                    1,
                    include_bytes!("../../gpui-flow/icons/hammer.svg"),
                    "Build",
                    "trunk build",
                ),
                node(
                    "deploy",
                    120.0,
                    360.0,
                    2,
                    include_bytes!("../../gpui-flow/icons/rocket.svg"),
                    "Deploy",
                    "This page",
                ),
            ]),
            default_edges: Some(vec![
                edge("push", "fmt"),
                edge("push", "test"),
                edge("push", "build"),
                edge("build", "deploy"),
            ]),
            node_types: [("job".to_string(), Rc::new(job_node) as _)].into(),
            layers: vec![
                (
                    LayerPosition::Background,
                    Rc::new(|flow, _, cx| Background::new(flow, cx).into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| {
                        Controls {
                            position: PanelPosition::BottomRight,
                            ..Controls::new(flow)
                        }
                        .into_any_element()
                    }),
                ),
            ],
            fit_view: true,
            fit_view_options: fit_view_options(),
            ..FlowProps::default()
        };
        let flow = cx.new(|cx| Flow::new(props, cx));
        cx.observe_global::<Page>(|this, cx| {
            let theme = FlowTheme::from(cx.global::<Page>().theme);
            this.flow.update(cx, |flow, cx| {
                flow.props.theme = theme;
                cx.notify();
            });
        })
        .detach();
        cx.observe_window_bounds(window, |this, _, cx| {
            this.flow.update(cx, |flow, cx| {
                flow.fit_view(fit_view_options(), TransitionOptions::default(), cx)
                    .detach();
            });
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let mut step = 0;
            loop {
                cx.background_executor().timer(STEP_DURATION).await;
                let next = this.update(cx, |this, cx| {
                    if cx.global::<Page>().playing {
                        step = (step + 1) % (3 + REST);
                        this.show_step(step, cx);
                    }
                });
                if next.is_err() {
                    break;
                }
            }
        })
        .detach();
        // the first frame measures the nodes, the second one draws them in place
        window.on_next_frame(|window, _| {
            window.on_next_frame(|window, _| window.on_next_frame(|_, _| flow_drawn()));
            window.refresh();
        });
        Self { flow }
    }

    fn show_step(&mut self, now: usize, cx: &mut Context<Self>) {
        self.flow.update(cx, |flow, cx| {
            for node in flow.nodes().to_vec() {
                flow.update_node_data(&node.id, move |job| job.now = now, cx);
            }
            for edge in flow.edges().to_vec() {
                let runs = flow
                    .node_lookup()
                    .get(&edge.target)
                    .is_some_and(|node| node.data.step == now);
                flow.update_edge(&edge.id, move |edge| edge.animated = Some(runs), cx);
            }
        });
    }
}

impl Render for Hero {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

fn job_node(props: NodeProps<Job>, _: &mut Window, _: &mut App) -> AnyElement {
    let theme = &props.theme;
    let job = &props.node.data;
    let active = props.selected || job.step == job.now;
    let icon = |data, color| svg().data(data).flex_none().size_4().text_color(color);
    let handle = |r#type, position| props.handle(r#type, position).size(props.px(9.0));
    div()
        .relative()
        .w(props.px(NODE_WIDTH))
        .whitespace_nowrap()
        // gpui paints the border of an element above its children, so it is a sibling of the handles
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(props.px(theme.node_radius.into()))
                .border(props.px(if active { 2.0 } else { 1.0 }))
                .border_color(if active {
                    theme.edge_selected
                } else {
                    theme.node_border
                })
                .bg(theme.node),
        )
        .child(
            div()
                .relative()
                .px_3()
                .py_2()
                .flex()
                .items_center()
                .gap_2()
                .text_color(theme.node_text)
                .child(icon(job.icon, theme.edge_selected))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().child(job.name))
                        .child(div().text_xs().child(job.detail)),
                )
                .when(job.now > job.step, |this| {
                    this.child(icon(
                        include_bytes!("../../gpui-flow/icons/check.svg"),
                        theme.edge_selected,
                    ))
                }),
        )
        .when(props.id != "push", |this| {
            this.child(handle(HandleType::Target, Position::Top))
        })
        .child(handle(HandleType::Source, Position::Bottom))
        .into_any_element()
}

pub fn open(cx: &mut App) {
    update_page(|_| ());
    cx.set_global(PAGE.get().expect("it was just set"));
    APP.set(Some(cx.to_async()));
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Hero::new(window, cx))
    })
    .detach_and_log_err(cx);
}
