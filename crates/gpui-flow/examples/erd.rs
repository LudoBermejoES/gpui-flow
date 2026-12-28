//! A database diagram with the look of the
//! [Database Schema Node](https://reactflow.dev/ui/components/database-schema-node) of React Flow
//! UI: every table is a node and every column has a handle on both sides. The keys, and the ends of
//! the relations, are our own additions. The buttons at the top right draw the ends as `1` and `n`
//! or as crow's feet.
//!
//! Drag from a column to another one of the same type to add a relation, one of them has to be a
//! primary key. Drag the end of a relation to move it, or select it and press backspace to remove it.
//!
//! `cargo run -p gpui-flow --example erd`

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, BoxShadow, Context, Entity, Focusable, FontWeight, Window, WindowOptions, div,
    point, prelude::*, px, rems, rgb, rgba, svg,
};
use gpui_flow::{
    Background, BaseEdge, Connection, ConnectionLineType, Controls, DefaultEdgeOptions, Edge,
    EdgeLabelRenderer, EdgePosition, EdgeProps, FlowEvent, HandleType, LayerPosition, MiniMap,
    Node, NodeData, NodeProps, Panel, PanelPosition, PathCommand, Position, ReactFlow,
    ReactFlowProps, XYPosition, get_edge_path, reconnect_edge,
};

// https://lucide.dev, see ../icons/LICENSE
const KEY: &[u8] = include_bytes!("../icons/key-round.svg");
const LINK: &[u8] = include_bytes!("../icons/link.svg");

// the default theme of shadcn/ui
const BORDER: u32 = 0xe5e5e5;
const FOREGROUND: u32 = 0x0a0a0a;
const SECONDARY: u32 = 0xf5f5f5;
const MUTED_FOREGROUND: u32 = 0x737373;

struct Column {
    name: &'static str,
    sql_type: &'static str,
    primary_key: bool,
}

struct Table {
    name: &'static str,
    position: XYPosition,
    columns: &'static [Column],
}

const fn pk(name: &'static str) -> Column {
    Column {
        name,
        sql_type: "uuid",
        primary_key: true,
    }
}

const fn col(name: &'static str, sql_type: &'static str) -> Column {
    Column {
        name,
        sql_type,
        primary_key: false,
    }
}

static TABLES: [Table; 8] = [
    Table {
        name: "users",
        position: XYPosition { x: 0.0, y: 60.0 },
        columns: &[
            pk("id"),
            col("email", "text"),
            col("name", "text"),
            col("created_at", "timestamptz"),
        ],
    },
    Table {
        name: "tags",
        position: XYPosition { x: 0.0, y: 260.0 },
        columns: &[pk("id"), col("name", "text")],
    },
    Table {
        name: "profiles",
        position: XYPosition {
            x: 320.0,
            y: -250.0,
        },
        columns: &[pk("user_id"), col("bio", "text"), col("avatar_url", "text")],
    },
    Table {
        name: "orders",
        position: XYPosition { x: 320.0, y: -90.0 },
        columns: &[
            pk("id"),
            col("user_id", "uuid"),
            col("status", "text"),
            col("created_at", "timestamptz"),
        ],
    },
    Table {
        name: "products",
        position: XYPosition { x: 320.0, y: 215.0 },
        columns: &[
            pk("id"),
            col("category_id", "uuid"),
            col("name", "text"),
            col("price", "numeric"),
        ],
    },
    Table {
        name: "order_items",
        position: XYPosition {
            x: 640.0,
            y: -120.0,
        },
        columns: &[
            pk("id"),
            col("order_id", "uuid"),
            col("product_id", "uuid"),
            col("quantity", "int4"),
        ],
    },
    Table {
        name: "reviews",
        position: XYPosition { x: 640.0, y: 60.0 },
        columns: &[
            pk("id"),
            col("product_id", "uuid"),
            col("author_id", "uuid"),
            col("rating", "int2"),
            col("body", "text"),
        ],
    },
    Table {
        name: "categories",
        position: XYPosition { x: 640.0, y: 300.0 },
        columns: &[pk("id"), col("name", "text"), col("slug", "text")],
    },
];

/// How many rows of a table take part in a relation.
#[derive(Clone, Copy, PartialEq)]
enum End {
    One,
    Many,
}

/// How the ends of the relations are drawn.
#[derive(Clone, Copy, PartialEq)]
enum Notation {
    Text,
    CrowsFoot,
}

/// The source and target end of a relation, `None` follows from the primary keys.
type RelationData = Option<[End; 2]>;

const RELATIONS: [([&str; 4], RelationData); 8] = [
    (["users", "id", "profiles", "user_id"], None),
    (["users", "id", "orders", "user_id"], None),
    (["users", "id", "reviews", "author_id"], None),
    (["orders", "id", "order_items", "order_id"], None),
    (["products", "id", "order_items", "product_id"], None),
    (["products", "id", "reviews", "product_id"], None),
    (["products", "category_id", "categories", "id"], None),
    // the table between them is left out, so the columns do not tell
    (
        ["tags", "id", "products", "id"],
        Some([End::Many, End::Many]),
    ),
];

#[derive(Clone)]
struct TableData {
    table: &'static Table,
    /// Names of the columns that refer to another table, see [`update_foreign_keys`].
    foreign_keys: Vec<&'static str>,
}

impl NodeData for TableData {}

type Flow = ReactFlow<TableData, RelationData>;

fn column(table: &str, column: Option<&str>) -> Option<&'static Column> {
    let table = TABLES.iter().find(|it| it.name == table)?;
    table.columns.iter().find(|it| Some(it.name) == column)
}

fn is_valid_relation(connection: &Connection) -> bool {
    let source = column(&connection.source, connection.source_handle.as_deref());
    let target = column(&connection.target, connection.target_handle.as_deref());
    source.zip(target).is_some_and(|(source, target)| {
        !std::ptr::eq(source, target)
            && source.sql_type == target.sql_type
            && (source.primary_key || target.primary_key)
    })
}

fn relation_ends(edge: &Edge<RelationData>) -> [End; 2] {
    let end = |table: &str, handle: &Option<String>| match column(table, handle.as_deref()) {
        Some(column) if column.primary_key => End::One,
        _ => End::Many,
    };
    edge.data.unwrap_or_else(|| {
        [
            end(&edge.source, &edge.source_handle),
            end(&edge.target, &edge.target_handle),
        ]
    })
}

/// The path of the default edge, with room for the notation at its ends.
fn relation(props: &EdgeProps<RelationData>, notation: Notation) -> BaseEdge {
    const ROOM: f64 = 18.0;
    let position = props.position;
    let outwards = |side| if side == Position::Left { -1.0 } else { 1.0 };
    let source_direction = outwards(position.source_position);
    let target_direction = outwards(position.target_position);
    let mut path = get_edge_path(
        ConnectionLineType::Bezier,
        EdgePosition {
            source_x: position.source_x + source_direction * ROOM,
            target_x: position.target_x + target_direction * ROOM,
            ..position
        },
    );
    let commands = &mut path.path.0;
    let source = XYPosition::new(position.source_x, position.source_y);
    let target = XYPosition::new(position.target_x, position.target_y);
    if let Some(PathCommand::MoveTo(start)) = commands.first().copied() {
        commands[0] = PathCommand::LineTo(start);
    }
    commands.insert(0, PathCommand::MoveTo(source));
    commands.push(PathCommand::LineTo(target));

    let ends = relation_ends(&props.edge);
    let label_renderers = [
        (ends[0], source, source_direction),
        (ends[1], target, target_direction),
    ]
    .map(|(end, at, direction)| match notation {
        Notation::Text => {
            let label = if end == End::One { "1" } else { "n" };
            EdgeLabelRenderer::new(at.x + direction * 12.0, at.y - 9.0, move |_, _| {
                div()
                    .text_size(rems(0.75))
                    .line_height(rems(1.0))
                    .text_color(rgb(FOREGROUND))
                    .child(label)
            })
        }
        Notation::CrowsFoot => {
            let symbol = match end {
                End::One => "M7-6V6M11-6V6",
                End::Many => "M0-6 12 0 0 6M15-6V6",
            };
            let left = if direction < 0.0 { -16 } else { 0 };
            let symbol = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{left} -8 16 16"><path d="{symbol}" transform="scale({direction} 1)" fill="none" stroke="black" stroke-width="1.5"/></svg>"#
            );
            EdgeLabelRenderer::new(at.x + direction * 8.0, at.y, move |_, _| {
                svg()
                    .data(symbol.as_bytes())
                    .size(rems(1.0))
                    .text_color(rgb(FOREGROUND))
            })
        }
    })
    .into();
    BaseEdge {
        label_renderers,
        ..BaseEdge::new(path)
    }
}

fn table_node(
    props: NodeProps<TableData, RelationData>,
    _: &mut Window,
    _: &mut App,
) -> AnyElement {
    let TableData {
        table,
        foreign_keys,
    } = &props.node.data;
    // `<BaseHandle />`
    let handle = |r#type, position, id: &str| {
        let offset = props.px(-5.5);
        props
            .handle(r#type, position)
            .id(id)
            .size(props.px(11.0))
            .mt(offset)
            .map(|handle| match position {
                Position::Left => handle.ml(offset),
                _ => handle.mr(offset),
            })
            .border_color(rgb(0xcbd5e1))
            .bg(rgb(0xf1f5f9))
    };
    let icon = |data| {
        svg()
            .data(data)
            .size(props.px(12.0))
            .text_color(rgb(MUTED_FOREGROUND))
    };
    let row = |(index, column): (usize, &Column)| {
        let is_foreign_key = foreign_keys.contains(&column.name);
        div()
            .id(column.name)
            .relative()
            .flex()
            .items_center()
            .justify_between()
            .gap(props.px(32.0))
            .h(props.px(32.0))
            .px(props.px(12.0))
            .hover(|style| style.bg(rgba(0xf5f5f580)))
            // the borders between the rows
            .when(index > 0, |this| {
                this.mt(props.px(1.0)).child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(props.px(-1.0))
                        .h(props.px(1.0))
                        .bg(rgb(BORDER)),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(props.px(4.0))
                    .font_weight(FontWeight::LIGHT)
                    .child(column.name)
                    .when(column.primary_key, |this| this.child(icon(KEY)))
                    .when(is_foreign_key, |this| this.child(icon(LINK))),
            )
            .child(div().font_weight(FontWeight::THIN).child(column.sql_type))
            .child(handle(HandleType::Target, Position::Left, column.name))
            .child(handle(HandleType::Source, Position::Right, column.name))
    };
    let shadow = |color, y: f32, blur: f32, spread: f32| BoxShadow {
        color,
        offset: point(px(0.0), props.px(y)),
        blur_radius: props.px(blur),
        spread_radius: props.px(spread),
        inset: false,
    };
    let ring = shadow(rgb(FOREGROUND).into(), 0.0, 0.0, 1.0);
    let shadows = if props.selected {
        let color = gpui::black().opacity(0.1);
        vec![
            shadow(color, 10.0, 15.0, -3.0),
            shadow(color, 4.0, 6.0, -4.0),
        ]
    } else {
        Vec::new()
    };
    div()
        .id("table")
        .relative()
        .w_full()
        .p(props.px(1.0))
        .rounded(props.px(8.0))
        .text_size(props.px(12.0))
        .line_height(props.px(16.0))
        .text_color(rgb(FOREGROUND))
        .whitespace_nowrap()
        .shadow(shadows.clone())
        .hover(|style| style.shadow([vec![ring], shadows].concat()))
        // a sibling of the handles, because gpui paints a border above the children
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(props.px(8.0))
                .border(props.px(1.0))
                .border_color(rgb(if props.selected {
                    MUTED_FOREGROUND
                } else {
                    BORDER
                }))
                .bg(gpui::white()),
        )
        .child(
            div()
                .relative()
                .mb(props.px(-4.0))
                .p(props.px(8.0))
                .rounded_t(props.px(7.0))
                .bg(rgb(SECONDARY))
                .text_size(props.px(14.0))
                .line_height(props.px(20.0))
                .text_color(rgb(MUTED_FOREGROUND))
                .child(table.name),
        )
        .children(table.columns.iter().enumerate().map(row))
        .into_any_element()
}

/// The buttons that choose the notation.
fn notation_panel(flow: &Entity<Flow>, notation: &Rc<Cell<Notation>>) -> Panel {
    let button = |(label, value)| {
        let (flow, notation) = (flow.clone(), notation.clone());
        div()
            .id(label)
            .px_2()
            .py_1()
            .rounded_sm()
            .cursor_pointer()
            .map(|this| match notation.get() == value {
                true => this
                    .bg(gpui::white())
                    .text_color(rgb(FOREGROUND))
                    .shadow_sm(),
                false => this.hover(|style| style.text_color(rgb(FOREGROUND))),
            })
            .child(label)
            .on_click(move |_, _, cx| {
                notation.set(value);
                flow.update(cx, |_, cx| cx.notify());
            })
    };
    let options = [
        ("1 – n", Notation::Text),
        ("Crow's foot", Notation::CrowsFoot),
    ];
    Panel::new(PanelPosition::TopRight)
        .flex()
        .gap_1()
        .p_1()
        .rounded_md()
        .bg(rgb(SECONDARY))
        .text_size(px(12.0))
        .text_color(rgb(MUTED_FOREGROUND))
        .children(options.map(button))
}

/// Marks the columns that refer to another table.
fn update_foreign_keys(flow: &mut Flow, cx: &mut Context<Flow>) {
    let foreign_keys: Vec<(String, Option<String>)> = flow
        .edges()
        .iter()
        .filter_map(|edge| match relation_ends(edge) {
            [End::Many, End::Many] => None,
            [End::Many, End::One] => Some((edge.source.clone(), edge.source_handle.clone())),
            _ => Some((edge.target.clone(), edge.target_handle.clone())),
        })
        .collect();
    for table in &TABLES {
        let names = table.columns.iter().map(|column| column.name);
        let names: Vec<_> = names
            .filter(|name| {
                foreign_keys
                    .iter()
                    .any(|(id, handle)| id == table.name && handle.as_deref() == Some(*name))
            })
            .collect();
        flow.update_node_data(
            table.name,
            move |data| data.foreign_keys = names.clone(),
            cx,
        );
    }
}

struct Erd {
    flow: Entity<Flow>,
}

impl Erd {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nodes = TABLES.iter().map(|table| {
            let data = TableData {
                table,
                foreign_keys: Vec::new(),
            };
            Node {
                r#type: Some("table".into()),
                ..Node::new(table.name, table.position, data)
            }
        });
        let options = DefaultEdgeOptions {
            r#type: Some("relation".into()),
            ..DefaultEdgeOptions::default()
        };
        let edges = RELATIONS.map(|(ends, data)| {
            let [source, source_handle, target, target_handle] = ends.map(String::from);
            let connection = Connection {
                source,
                source_handle: Some(source_handle),
                target,
                target_handle: Some(target_handle),
            };
            Edge {
                data,
                ..options.new_edge(connection)
            }
        });
        let notation = Rc::new(Cell::new(Notation::Text));
        let edge_notation = notation.clone();
        let props = ReactFlowProps {
            default_nodes: Some(nodes.collect()),
            default_edges: Some(edges.into()),
            node_types: [("table".to_string(), Rc::new(table_node) as _)].into(),
            edge_types: [(
                "relation".to_string(),
                Rc::new(move |props: &_, _: &_| relation(props, edge_notation.get())) as _,
            )]
            .into(),
            default_edge_options: Some(options),
            is_valid_connection: Some(Rc::new(is_valid_relation)),
            edges_reconnectable: true,
            min_zoom: 0.2,
            fit_view: true,
            layers: vec![
                (
                    LayerPosition::Background,
                    Rc::new(|flow, _, cx| Background::new(flow, cx).into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| Controls::new(flow).into_any_element()),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(|flow, _, _| {
                        MiniMap {
                            pannable: true,
                            ..MiniMap::new(flow)
                        }
                        .into_any_element()
                    }),
                ),
                (
                    LayerPosition::Foreground,
                    Rc::new(move |flow, _, _| notation_panel(flow, &notation).into_any_element()),
                ),
            ],
            ..ReactFlowProps::default()
        };
        let flow = cx.new(|cx| {
            let mut flow = ReactFlow::new(props, cx);
            update_foreign_keys(&mut flow, cx);
            flow
        });
        cx.subscribe(&flow, |_, flow, event, cx| match event {
            FlowEvent::Reconnect { edge, connection } => flow.update(cx, |flow, cx| {
                let connection = connection.clone();
                let edges = reconnect_edge(edge, connection, flow.edges(), Default::default());
                flow.set_edges(edges, cx);
                update_foreign_keys(flow, cx);
            }),
            FlowEvent::Connect(_) | FlowEvent::EdgesChange(_) => {
                flow.update(cx, update_foreign_keys);
            }
            _ => {}
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self { flow }
    }
}

impl Render for Erd {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Erd::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn foreign_keys_follow_the_relations(cx: &mut gpui::TestAppContext) {
        let (erd, cx) = cx.add_window_view(Erd::new);
        let flow = erd.read_with(cx, |erd, _| erd.flow.clone());
        let foreign_keys = |cx: &mut gpui::VisualTestContext, table: &str| {
            flow.read_with(cx, |flow, _| {
                flow.node_lookup()[table].data.foreign_keys.clone()
            })
        };
        assert_eq!(foreign_keys(cx, "reviews"), ["product_id", "author_id"]);
        // the source and not the target of its relation
        assert_eq!(foreign_keys(cx, "products"), ["category_id"]);

        // every relation has both of its handles, and types that match
        flow.read_with(cx, |flow, _| {
            for edge in flow.edges() {
                assert!(flow.base_edge(edge).is_some(), "{}", edge.id);
                assert!(is_valid_relation(&Connection {
                    source: edge.source.clone(),
                    source_handle: edge.source_handle.clone(),
                    target: edge.target.clone(),
                    target_handle: edge.target_handle.clone(),
                }));
            }
        });

        flow.update(cx, |flow, cx| flow.delete_elements(&["products"], &[], cx));
        cx.run_until_parked();
        assert_eq!(foreign_keys(cx, "reviews"), ["author_id"]);
    }

    #[test]
    fn keys_tell_the_kind_of_a_relation() {
        use End::{Many, One};
        let ends = |[source, source_handle, target, target_handle]: [&str; 4], data| {
            relation_ends(&Edge {
                source_handle: Some(source_handle.into()),
                target_handle: Some(target_handle.into()),
                data,
                ..Edge::new("", source, target)
            })
        };
        assert!(ends(["users", "id", "profiles", "user_id"], None) == [One, One]);
        assert!(ends(["users", "id", "orders", "user_id"], None) == [One, Many]);
        assert!(ends(["orders", "user_id", "users", "id"], None) == [Many, One]);
        let many = Some([Many, Many]);
        assert!(ends(["tags", "id", "products", "id"], many) == [Many, Many]);
    }

    #[test]
    fn types_have_to_match() {
        let to = |target: &str, column: &str| {
            is_valid_relation(&Connection {
                source: "users".into(),
                source_handle: Some("id".into()),
                target: target.into(),
                target_handle: Some(column.into()),
            })
        };
        assert!(to("orders", "user_id"));
        assert!(!to("orders", "status"));
        assert!(!to("users", "id"));
    }
}
