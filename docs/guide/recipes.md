# Recipes

- [Drag from a sidebar](#drag-from-a-sidebar)
- [Context menu](#context-menu)
- [Buttons on edges](#buttons-on-edges)
- [Undo and redo](#undo-and-redo)
- [Copy and paste](#copy-and-paste)
- [Confirm a deletion](#confirm-a-deletion)
- [Automatic layout](#automatic-layout)
- [Test your editor](#test-your-editor)

## Drag from a sidebar

Drag and drop of gpui, and `screen_to_flow_position` for the place.

```rust
use gpui::{Context, Entity, Focusable, SharedString, Window, div, prelude::*, px};
use gpui_flow::*;

struct Editor {
    flow: Entity<Flow<SharedString>>,
    next_id: usize,
}

/// What is dragged, and what is drawn under the pointer meanwhile.
#[derive(Clone)]
struct Card(SharedString);

impl Render for Card {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().p_2().child(self.0.clone())
    }
}

impl Editor {
    fn drop_card(&mut self, card: &Card, window: &mut Window, cx: &mut Context<Self>) {
        self.next_id += 1;
        let id = format!("card-{}", self.next_id);
        self.flow.update(cx, |flow, cx| {
            let at = flow.screen_to_flow_position(window.mouse_position());
            flow.add_nodes(vec![Node::new(&id, at, card.0.clone())], cx);
            flow.add_selected_nodes(&[&id], cx);
        });
        window.focus(&self.flow.focus_handle(cx), cx);
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let card = |label: &'static str| {
            div()
                .id(label)
                .p_2()
                .child(label)
                .on_drag(Card(label.into()), |card, _, _, cx| cx.new(|_| card.clone()))
        };
        div()
            .flex()
            .size_full()
            .child(div().w(px(160.0)).child(card("Request")).child(card("Filter")))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .on_drop(cx.listener(Self::drop_card))
                    .child(self.flow.clone()),
            )
    }
}
```

## Context menu

Events have no position; `subscribe_in` gives the window that does.

```rust
use gpui::{
    Context, Entity, Pixels, Point, SharedString, Window, anchored, deferred, div, prelude::*, rgb,
};
use gpui_flow::*;

struct Editor {
    flow: Entity<Flow<SharedString>>,
    menu: Option<(String, Point<Pixels>)>,
}

impl Editor {
    fn new(flow: Entity<Flow<SharedString>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.subscribe_in(&flow, window, |this, _, event, window, cx| {
            this.menu = match event {
                FlowEvent::NodeContextMenu(node) => {
                    Some((node.id.clone(), window.mouse_position()))
                }
                FlowEvent::PaneClick | FlowEvent::NodeClick(_) | FlowEvent::MoveStart(_) => None,
                _ => return,
            };
            cx.notify();
        })
        .detach();
        Self { flow, menu: None }
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let menu = self.menu.clone().map(|(id, at)| {
            let delete = cx.listener(move |this, _, _, cx| {
                this.menu = None;
                this.flow.update(cx, |flow, cx| flow.delete_elements(&[&id], &[], cx));
                cx.notify();
            });
            let item = div().id("delete").p_2().child("Delete").on_click(delete);
            // above everything, and moved to stay inside of the window
            deferred(anchored().position(at).child(div().occlude().bg(rgb(0xffffff)).child(item)))
        });
        div().size_full().child(self.flow.clone()).children(menu)
    }
}
```

## Buttons on edges

An edge renderer gets no entity. Capture a weak handle to the owner of the flow; a strong one would keep both alive forever.

```rust
use std::rc::Rc;

use gpui::{App, AppContext, Context, Entity, SharedString, WeakEntity, Window, div, prelude::*};
use gpui_flow::*;

struct Editor {
    flow: Entity<Flow<SharedString>>,
}

fn delete_edge(props: &EdgeProps<()>, editor: &WeakEntity<Editor>) -> BaseEdge {
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    let (id, editor) = (props.edge.id.clone(), editor.clone());
    let button = move |_: &mut Window, _: &mut App| {
        let (id, editor) = (id.clone(), editor.clone());
        div().id("delete").occlude().px_1().child("×").on_click(move |_, _, cx| {
            let delete = |editor: &mut Editor, cx: &mut Context<Editor>| {
                editor.flow.update(cx, |flow, cx| flow.delete_elements(&[], &[&id], cx));
            };
            editor.update(cx, delete).ok();
        })
    };
    BaseEdge {
        label_renderers: vec![EdgeLabelRenderer::new(path.label_x, path.label_y, button)],
        ..BaseEdge::from_edge(&props.edge, path)
    }
}

impl Editor {
    fn new(cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let render = move |props: &EdgeProps<()>, _: &Flow<SharedString>| delete_edge(props, &this);
        let props = FlowProps {
            default_nodes: Some(Vec::new()),
            default_edges: Some(Vec::new()),
            edge_types: [("delete".to_string(), Rc::new(render) as _)].into(),
            // drawn edges get it too
            default_edge_options: Some(DefaultEdgeOptions {
                r#type: Some("delete".into()),
                ..DefaultEdgeOptions::default()
            }),
            elevate_edges_on_select: false,
            ..FlowProps::default()
        };
        Self { flow: cx.new(|cx| Flow::new(props, cx)) }
    }
}
```

## Undo and redo

Nodes and edges are `Arc`s, so a snapshot of both lists costs little. Take one after each step that a user would undo.

```rust
use std::sync::Arc;

use gpui::{Context, Entity, KeyBinding, SharedString, Window, actions, div, prelude::*};
use gpui_flow::*;

actions!(editor, [Undo, Redo]);

type Snapshot = (Vec<Arc<Node<SharedString>>>, Vec<Arc<Edge>>);

struct Editor {
    flow: Entity<Flow<SharedString>>,
    states: Vec<Snapshot>,
    /// The state that is shown.
    at: usize,
}

impl Editor {
    fn new(flow: Entity<Flow<SharedString>>, cx: &mut Context<Self>) -> Self {
        let [undo, redo] = if cfg!(target_os = "macos") {
            ["cmd-z", "cmd-shift-z"]
        } else {
            ["ctrl-z", "ctrl-shift-z"]
        };
        cx.bind_keys([
            KeyBinding::new(undo, Undo, Some("Editor")),
            KeyBinding::new(redo, Redo, Some("Editor")),
        ]);
        cx.subscribe(&flow, |this, _, event, cx| match event {
            FlowEvent::NodeDragStop { .. } | FlowEvent::Connect(_) | FlowEvent::Delete { .. } => {
                this.record(cx);
            }
            _ => {}
        })
        .detach();
        let states = vec![Self::snapshot(&flow, cx)];
        Self { flow, states, at: 0 }
    }

    fn snapshot(flow: &Entity<Flow<SharedString>>, cx: &mut Context<Self>) -> Snapshot {
        let flow = flow.read(cx);
        (flow.nodes().to_vec(), flow.edges().to_vec())
    }

    /// Call it also after your own changes, like adding a node.
    fn record(&mut self, cx: &mut Context<Self>) {
        self.states.truncate(self.at + 1);
        self.states.push(Self::snapshot(&self.flow, cx));
        self.at += 1;
    }

    fn show(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some((nodes, edges)) = self.states.get(at).cloned() else { return };
        self.at = at;
        self.flow.update(cx, |flow, cx| {
            flow.set_nodes(nodes, cx);
            flow.set_edges(edges, cx);
        });
    }

    fn undo(&mut self, _: &Undo, _: &mut Window, cx: &mut Context<Self>) {
        self.show(self.at.wrapping_sub(1), cx);
    }

    fn redo(&mut self, _: &Redo, _: &mut Window, cx: &mut Context<Self>) {
        self.show(self.at + 1, cx);
    }
}

impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .key_context("Editor")
            .on_action(cx.listener(Self::undo))
            .on_action(cx.listener(Self::redo))
            .child(self.flow.clone())
    }
}
```

The arrow keys report no `NodeDragStop`; to undo them too, record on their `NodesChange`.

## Copy and paste

```rust
use std::collections::HashSet;

use gpui::{Context, SharedString};
use gpui_flow::*;

#[derive(Default)]
struct Clipboard {
    nodes: Vec<Node<SharedString>>,
    edges: Vec<Edge>,
    pasted: usize,
}

impl Clipboard {
    /// The selected nodes and the edges between them.
    fn copy(&mut self, flow: &Flow<SharedString>) {
        let selected = flow.nodes().iter().filter(|node| node.selected == Some(true));
        self.nodes = selected.map(|node| Node::clone(node)).collect();
        let ids: HashSet<_> = self.nodes.iter().map(|node| node.id.as_str()).collect();
        let inside = |edge: &Edge| {
            ids.contains(edge.source.as_str()) && ids.contains(edge.target.as_str())
        };
        let edges = flow.edges().iter().filter(|edge| inside(edge));
        self.edges = edges.map(|edge| Edge::clone(edge)).collect();
    }

    /// Adds them with new ids, moved a little, and selects them.
    fn paste(&mut self, flow: &mut Flow<SharedString>, cx: &mut Context<Flow<SharedString>>) {
        self.pasted += 1;
        let copied: HashSet<_> = self.nodes.iter().map(|node| node.id.clone()).collect();
        let suffix = format!("-copy-{}", self.pasted);
        let renamed = |id: &str| format!("{id}{suffix}");
        let nodes = self.nodes.iter().map(|node| {
            let mut node = node.clone();
            node.id = renamed(&node.id);
            node.selected = Some(false);
            match &node.parent_id {
                // it moves with its copied parent
                Some(parent) if copied.contains(parent) => node.parent_id = Some(renamed(parent)),
                _ => {
                    node.position.x += 30.0;
                    node.position.y += 30.0;
                }
            }
            node
        });
        let nodes: Vec<_> = nodes.collect();
        let edges = self.edges.iter().map(|edge| Edge {
            id: renamed(&edge.id),
            source: renamed(&edge.source),
            target: renamed(&edge.target),
            selected: Some(false),
            ..edge.clone()
        });
        let ids: Vec<_> = nodes.iter().map(|node| node.id.clone()).collect();
        flow.add_edges(edges.collect(), cx);
        flow.add_nodes(nodes, cx);
        flow.unselect_all(cx);
        flow.add_selected_nodes(&ids.iter().map(String::as_str).collect::<Vec<_>>(), cx);
    }
}
```

The suffix is unique as long as one `Clipboard` lives as long as the flow; use ids of your own if flows are saved. Bind it to keys as in [Undo and redo](#undo-and-redo).

## Confirm a deletion

`on_before_delete` returns a task, so it can wait for the answer to a dialog. It is also called when nothing is selected.

```rust
use std::rc::Rc;

use gpui::{PromptLevel, SharedString, Task, Window};
use gpui_flow::*;

fn props(window: &Window) -> FlowProps<SharedString> {
    let window = window.window_handle();
    FlowProps {
        on_before_delete: Some(Rc::new(move |elements: DeleteElements<SharedString, ()>, cx| {
            if elements.nodes.is_empty() {
                return Task::ready(OnBeforeDeleteResult::Delete);
            }
            let question = format!("Delete {} nodes?", elements.nodes.len());
            let answer = window.update(cx, |_, window, cx| {
                window.prompt(PromptLevel::Warning, &question, None, &["Delete", "Cancel"], cx)
            });
            cx.spawn(async move |_| {
                let Ok(answer) = answer else { return OnBeforeDeleteResult::Cancel };
                match answer.await {
                    Ok(0) => OnBeforeDeleteResult::Delete,
                    _ => OnBeforeDeleteResult::Cancel,
                }
            })
        })),
        ..FlowProps::default()
    }
}
```

## Automatic layout

gpui-flow has no layout algorithm, like React Flow. The measured sizes are in `node_lookup()`, for any crate or a simple one of your own: here each node goes one row below the lowest of its sources.

```rust
use std::{collections::HashMap, sync::Arc};

use gpui::{Context, SharedString};
use gpui_flow::*;

fn layout(flow: &mut Flow<SharedString>, cx: &mut Context<Flow<SharedString>>) {
    const GAP: f64 = 60.0;
    let mut rows: HashMap<&str, usize> = HashMap::new();
    // the longest way to a node without a loop has fewer steps than there are nodes
    for _ in flow.nodes() {
        for edge in flow.edges() {
            let row = rows.get(edge.source.as_str()).copied().unwrap_or(0) + 1;
            let target = rows.entry(&edge.target).or_default();
            *target = row.max(*target).min(flow.nodes().len());
        }
    }
    let sizes: HashMap<_, _> = flow
        .node_lookup()
        .iter()
        .map(|(id, node)| (id.as_str(), get_node_dimensions(node)))
        .collect();
    let height = sizes.values().map(|size| size.height).fold(0.0, f64::max);
    let mut next_x: HashMap<usize, f64> = HashMap::new();
    let nodes = flow.nodes().iter().map(|node| {
        let row = rows.get(node.id.as_str()).copied().unwrap_or(0);
        let x = next_x.entry(row).or_default();
        let position = XYPosition::new(*x, row as f64 * (height + GAP));
        *x += sizes[node.id.as_str()].width + GAP;
        Arc::new(Node { position, ..Node::clone(node) })
    });
    let nodes = nodes.collect();
    flow.set_nodes(nodes, cx);
    let animation = TransitionOptions::duration(std::time::Duration::from_millis(300));
    flow.fit_view(FitViewOptionsBase::default(), animation, cx).detach();
}
```

Run it once `nodes_initialized(false)` is true. It is for flows without child nodes.

## Test your editor

With the `test-support` feature of `gpui` in `dev-dependencies`, tests run without a window on the screen:

```rust
use gpui::{AppContext, Modifiers, MouseButton, SharedString, TestAppContext, point, px, size};
use gpui_flow::*;

#[gpui::test]
fn a_drag_moves_a_node(cx: &mut TestAppContext) {
    let (flow, cx) = cx.add_window_view(|_, cx| {
        let props = FlowProps::<SharedString> {
            default_nodes: Some(vec![Node::new("a", XYPosition::new(100.0, 100.0), "A".into())]),
            ..FlowProps::default()
        };
        Flow::new(props, cx)
    });
    cx.simulate_resize(size(px(800.0), px(600.0)));
    cx.run_until_parked();

    let start = point(px(150.0), px(110.0));
    cx.simulate_mouse_down(start, MouseButton::Left, Modifiers::default());
    // the first move past the threshold starts the drag, the node follows from there on
    for x in [2.0, 30.0, 62.0] {
        let at = start + point(px(x), px(0.0));
        cx.simulate_mouse_move(at, MouseButton::Left, Modifiers::default());
    }
    cx.simulate_mouse_up(start + point(px(62.0), px(0.0)), MouseButton::Left, Modifiers::default());
    cx.run_until_parked();

    let position = flow.read_with(cx, |flow, _| flow.nodes()[0].position);
    assert_eq!(position, XYPosition::new(160.0, 100.0));
}
```
