//! Đặt component của gpui-kit vào node của gpui-flow rồi zoom. Xem README.md.
//!
//! Biến môi trường: `ZOOM`, `FONT` (cỡ chữ theme), `MEASURE=1` (in kích thước rồi thoát),
//! `NO_OCCLUDE=1` (bỏ `.occlude()` quanh component), `REFINE=1` (nhân tay padding, bo góc và
//! chiều cao với zoom ở những component cho phép).

use std::{cell::RefCell, collections::BTreeMap, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, Focusable, IntoElement, Pixels, SharedString,
    TitlebarOptions, Window, WindowBounds, WindowOptions, canvas, div, point, prelude::*, px, size,
};
use gpui_component::{
    ActiveTheme, IndexPath, Root, Theme,
    button::{Button, ButtonVariants},
    checkbox::Checkbox,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    progress::Progress,
    radio::Radio,
    select::{Select, SelectEvent, SelectState},
    slider::{Slider, SliderEvent, SliderState},
    switch::Switch,
};
use gpui_flow::{
    Edge, FlowEvent, HandleType, Node, NodeProps, Position, ReactFlow, ReactFlowProps,
    TransitionOptions, Viewport, XYPosition,
};

type Probes = Rc<RefCell<BTreeMap<&'static str, Bounds<Pixels>>>>;

const ZOOMS: [f64; 7] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0];

fn env(name: &str) -> Option<f64> {
    std::env::var(name).ok()?.parse().ok()
}

struct Controls {
    input: Entity<InputState>,
    textarea: Entity<TextareaState>,
    select: Entity<SelectState<Vec<SharedString>>>,
    slider: Entity<SliderState>,
    checked: bool,
    on: bool,
    clicks: usize,
}

struct Spike {
    /// Ô nhập ngoài flow, để đối chiếu.
    outside: Entity<InputState>,
    probes: Probes,
    flow: Entity<ReactFlow<SharedString>>,
}

/// Ghi lại khung của component như gpui đã bố cục.
fn probe(name: &'static str, probes: &Probes, element: impl IntoElement) -> AnyElement {
    let probes = probes.clone();
    div()
        .relative()
        .child(element)
        .child(
            canvas(
                move |bounds, _, _| {
                    probes.borrow_mut().insert(name, bounds);
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

fn kit_node(
    props: NodeProps<SharedString>,
    controls: &Entity<Controls>,
    probes: &Probes,
    cx: &mut App,
) -> AnyElement {
    let state = controls.read(cx);
    let refine = env("REFINE").is_some();
    let radius = props.px(cx.theme().radius.as_f32());
    let (button, checkbox, radio, switch) = (
        controls.clone(),
        controls.clone(),
        controls.clone(),
        controls.clone(),
    );
    let row = || div().flex().items_center().gap_3();
    let body = div()
        .when(env("NO_OCCLUDE").is_none(), |this| this.occlude())
        .flex()
        .flex_col()
        .gap_2()
        .child(
            row()
                .child(probe(
                    "button",
                    probes,
                    Button::new("button")
                        .primary()
                        .label(format!("Chạy ({})", state.clicks))
                        .when(refine, |this| this.rounded(radius))
                        .on_click(move |_, _, cx| {
                            button.update(cx, |state, cx| {
                                state.clicks += 1;
                                println!("button {}", state.clicks);
                                cx.notify();
                            })
                        }),
                ))
                .child(probe(
                    "checkbox",
                    probes,
                    Checkbox::new("checkbox")
                        .label("Checkbox")
                        .checked(state.checked)
                        .on_change(move |checked, _, cx| {
                            println!("checkbox {checked}");
                            checkbox.update(cx, |state, cx| {
                                state.checked = *checked;
                                cx.notify();
                            })
                        }),
                )),
        )
        .child(
            row()
                .child(probe(
                    "switch",
                    probes,
                    Switch::new("switch")
                        .checked(state.on)
                        .on_change(move |on, _, cx| {
                            println!("switch {on}");
                            switch.update(cx, |state, cx| {
                                state.on = *on;
                                cx.notify();
                            })
                        }),
                ))
                .child(probe(
                    "radio",
                    probes,
                    Radio::new("radio")
                        .label("Radio")
                        .checked(state.on)
                        .on_change(move |on, _, cx| {
                            println!("radio {on}");
                            radio.update(cx, |state, cx| {
                                state.on = *on;
                                cx.notify();
                            })
                        }),
                )),
        )
        .child(probe(
            "select",
            probes,
            Select::new(&state.select).when(refine, |this| this.px(props.px(10.0)).rounded(radius)),
        ))
        .child(probe(
            "input",
            probes,
            Input::new(&state.input).when(refine, |this| {
                this.px(props.px(10.0)).py(props.px(8.0)).rounded(radius)
            }),
        ))
        .child(probe(
            "textarea",
            probes,
            Textarea::new(&state.textarea).when(refine, |this| this.rounded(radius)),
        ))
        .child(probe("slider", probes, Slider::new(&state.slider)))
        .child(probe(
            "progress",
            probes,
            Progress::new("progress")
                .value(60.0)
                .when(refine, |this| this.h(props.px(8.0))),
        ));

    div()
        .relative()
        .w(props.px(260.0))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(props.px(8.0))
                .border(props.px(1.0))
                .border_color(cx.theme().border)
                .bg(cx.theme().background),
        )
        .child(
            div()
                .relative()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .text_sm()
                .child(probe("title", probes, props.node.data.clone()))
                .child(body),
        )
        .child(props.handle(HandleType::Target, Position::Left))
        .child(props.handle(HandleType::Source, Position::Right))
        .into_any_element()
}

impl Spike {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let options = ["Trung bình", "Tổng", "Lớn nhất"];
        let controls = cx.new(|cx: &mut Context<Controls>| {
            let input = cx.new(|cx| InputState::new(window, cx).default_value("xin chào gpui"));
            let textarea = cx.new(|cx| {
                TextareaState::new(window, cx)
                    .default_value("Đoạn chữ đủ dài để phải xuống dòng bên trong node khi zoom.")
            });
            let options = options.map(SharedString::from).to_vec();
            let select =
                cx.new(|cx| SelectState::new(options, Some(IndexPath::default()), window, cx));
            let slider = cx.new(|_| SliderState::new().max(100.0).default_value(40.0));
            cx.subscribe(&input, |_, input, event, cx| match event {
                InputEvent::Change => println!("input {:?}", input.read(cx).value()),
                InputEvent::Focus => println!("input focus"),
                _ => {}
            })
            .detach();
            cx.subscribe(&select, |_, _, SelectEvent::Confirm(value), _| {
                println!("select {value:?}")
            })
            .detach();
            cx.subscribe(&slider, |_, _, event, _| {
                if let SliderEvent::Release(value) = event {
                    println!("slider {value:?}")
                }
            })
            .detach();
            Controls {
                input,
                textarea,
                select,
                slider,
                checked: true,
                on: true,
                clicks: 0,
            }
        });
        let probes = Probes::default();
        let renderer = {
            let (controls, probes) = (controls.clone(), probes.clone());
            Rc::new(
                move |props: NodeProps<SharedString>, _: &mut Window, cx: &mut App| {
                    kit_node(props, &controls, &probes, cx)
                },
            )
        };
        let node = |id: &str, r#type: &str, label: &'static str, x| Node {
            r#type: Some(r#type.into()),
            ..Node::new(id, XYPosition { x, y: 0.0 }, SharedString::from(label))
        };
        let zoom = env("ZOOM").unwrap_or(1.0);
        let viewport = Viewport {
            x: 20.0,
            y: 20.0,
            zoom,
        };
        let props = ReactFlowProps {
            default_nodes: Some(vec![
                node("kit", "kit", "Node gpui-kit", 0.0),
                node("next", "default", "Node thường", 330.0),
            ]),
            default_edges: Some(vec![Edge::new("e", "kit", "next")]),
            node_types: [("kit".to_string(), renderer as _)].into(),
            default_viewport: viewport,
            min_zoom: 0.1,
            max_zoom: 4.0,
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| ReactFlow::new(props, cx));
        cx.observe(&controls, {
            let flow = flow.clone();
            move |_, _, cx| flow.update(cx, |_, cx| cx.notify())
        })
        .detach();
        cx.subscribe(&flow, |_, _, event, _| match event {
            FlowEvent::NodeDragStart { node, .. } => println!("flow: kéo node {}", node.id),
            FlowEvent::NodeClick(node) => println!("flow: bấm node {}", node.id),
            FlowEvent::PaneClick => println!("flow: bấm nền"),
            FlowEvent::MoveEnd(viewport) => println!("flow: {viewport:?}"),
            FlowEvent::Delete { nodes, .. } => println!("flow: xóa {} node", nodes.len()),
            _ => {}
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);

        let outside = cx.new(|cx| InputState::new(window, cx).default_value("xin chào gpui"));
        cx.subscribe(&outside, |_, input, event, cx| {
            if let InputEvent::Change = event {
                println!("outside {:?}", input.read(cx).value())
            }
        })
        .detach();
        let measured = probes.clone();
        let measure = env("MEASURE").is_some();
        let handle = flow.clone();
        cx.spawn(async move |_, cx| {
            let pause = cx.background_executor().clone();
            pause.timer(Duration::from_millis(1500)).await;
            for zoom in if measure { ZOOMS.to_vec() } else { vec![zoom] } {
                handle.update(cx, |flow, cx| {
                    let viewport = Viewport { zoom, ..viewport };
                    flow.set_viewport(viewport, TransitionOptions::default(), cx);
                });
                pause.timer(Duration::from_millis(400)).await;
                for (name, bounds) in measured.borrow().iter() {
                    let Bounds { origin, size } = bounds;
                    println!(
                        "probe {zoom} {name} {} {} {} {}",
                        origin.x.as_f32(),
                        origin.y.as_f32(),
                        size.width.as_f32(),
                        size.height.as_f32()
                    );
                }
            }
            if measure {
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        Self {
            flow,
            outside,
            probes,
        }
    }
}

impl Render for Spike {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let outside = probe("outside", &self.probes, Input::new(&self.outside));
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().flex_1().child(self.flow.clone()))
            .child(div().p_3().w(px(260.0)).text_sm().child(outside))
    }
}

fn main() {
    gpui_platform::application()
        .with_assets(gpui_kit_assets::Assets)
        .run(|cx: &mut App| {
            gpui_component::init(cx);
            if let Some(font) = env("FONT") {
                Theme::global_mut(cx).font_size = px(font as f32);
            }
            let bounds = Bounds {
                origin: point(px(0.0), px(0.0)),
                size: size(px(1100.0), px(1000.0)),
            };
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions::default()),
                ..WindowOptions::default()
            };
            cx.open_window(options, |window, cx| {
                let spike = cx.new(|cx| Spike::new(window, cx));
                cx.new(|cx| Root::new(spike, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
