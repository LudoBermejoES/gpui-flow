//! A database diagram: every table is a node and every column has its own handles. Drag from a
//! primary key to a column of the same type to add a foreign key, drag the end of a relation to move
//! it, or select it and press backspace to remove it.
//!
//! `cargo run -p gpui-flow --example erd`

use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, Entity, Focusable, Window, WindowOptions, div, prelude::*, rgb, svg,
    white,
};
use gpui_flow::{
    Background, BaseEdge, Connection, ConnectionLineType, Controls, DefaultEdgeOptions, EdgeProps,
    EdgeText, FlowEvent, HandleType, LayerPosition, MiniMap, Node, NodeData, NodeProps, Position,
    ReactFlow, ReactFlowProps, XYPosition, get_edge_path, reconnect_edge,
};

// https://lucide.dev, see ../icons/LICENSE
const TABLE: &[u8] = include_bytes!("../icons/table-2.svg");
const KEY: &[u8] = include_bytes!("../icons/key-round.svg");
const LINK: &[u8] = include_bytes!("../icons/link.svg");

struct Column {
    name: &'static str,
    sql_type: &'static str,
    primary_key: bool,
}

struct Table {
    name: &'static str,
    color: u32,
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

static TABLES: [Table; 7] = [
    Table {
        name: "users",
        color: 0x2563eb,
        position: XYPosition { x: 0.0, y: 0.0 },
        columns: &[
            pk("id"),
            col("email", "text"),
            col("name", "text"),
            col("created_at", "timestamptz"),
        ],
    },
    Table {
        name: "categories",
        color: 0xd97706,
        position: XYPosition { x: 0.0, y: 176.0 },
        columns: &[pk("id"), col("name", "text"), col("slug", "text")],
    },
    Table {
        name: "profiles",
        color: 0x2563eb,
        position: XYPosition {
            x: 340.0,
            y: -290.0,
        },
        // a primary key that is also a foreign key makes the relation 1-1
        columns: &[pk("user_id"), col("bio", "text"), col("avatar_url", "text")],
    },
    Table {
        name: "orders",
        color: 0x059669,
        position: XYPosition {
            x: 340.0,
            y: -150.0,
        },
        columns: &[
            pk("id"),
            col("user_id", "uuid"),
            col("status", "text"),
            col("created_at", "timestamptz"),
        ],
    },
    Table {
        name: "products",
        color: 0xd97706,
        position: XYPosition { x: 340.0, y: 150.0 },
        columns: &[
            pk("id"),
            col("category_id", "uuid"),
            col("name", "text"),
            col("price", "numeric"),
        ],
    },
    Table {
        name: "order_items",
        color: 0x059669,
        position: XYPosition {
            x: 680.0,
            y: -176.0,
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
        color: 0x7c3aed,
        position: XYPosition { x: 680.0, y: 20.0 },
        columns: &[
            pk("id"),
            col("product_id", "uuid"),
            col("author_id", "uuid"),
            col("rating", "int2"),
            col("body", "text"),
        ],
    },
];

/// From the primary key to the foreign key.
const RELATIONS: [[&str; 4]; 7] = [
    ["users", "id", "profiles", "user_id"],
    ["users", "id", "orders", "user_id"],
    ["users", "id", "reviews", "author_id"],
    ["categories", "id", "products", "category_id"],
    ["orders", "id", "order_items", "order_id"],
    ["products", "id", "order_items", "product_id"],
    ["products", "id", "reviews", "product_id"],
];

#[derive(Clone)]
struct TableData {
    table: &'static Table,
    /// Names of the columns that have a relation, see [`update_foreign_keys`].
    foreign_keys: Vec<&'static str>,
}

impl NodeData for TableData {}

type Flow = ReactFlow<TableData>;

fn column(table: &str, column: Option<&str>) -> Option<&'static Column> {
    let table = TABLES.iter().find(|it| it.name == table)?;
    table.columns.iter().find(|it| Some(it.name) == column)
}

/// Only primary keys have a source handle, so the types are left to check.
fn is_valid_relation(connection: &Connection) -> bool {
    let source = column(&connection.source, connection.source_handle.as_deref());
    let target = column(&connection.target, connection.target_handle.as_deref());
    source.zip(target).is_some_and(|(source, target)| {
        !std::ptr::eq(source, target) && source.sql_type == target.sql_type
    })
}

fn relation(props: &EdgeProps<()>) -> BaseEdge {
    let edge = &props.edge;
    let path = get_edge_path(ConnectionLineType::SmoothStep, props.position);
    let is_unique = column(&edge.target, edge.target_handle.as_deref())
        .is_some_and(|column| column.primary_key);
    let label = if is_unique { "1-1" } else { "1-n" };
    BaseEdge {
        label: Some(EdgeText::new(path.label_x, path.label_y, label)),
        color: props.selected.then(|| rgb(0x2563eb).into()),
        stroke_width: 1.5,
        ..BaseEdge::new(path)
    }
}

fn table_node(props: NodeProps<TableData>, _: &mut Window, _: &mut App) -> AnyElement {
    let theme = props.theme;
    let TableData {
        table,
        foreign_keys,
    } = &props.node.data;
    let muted = theme.node_text.opacity(0.6);
    // an svg does not inherit the text color
    let icon = |data, color| svg().data(data).size(props.px(12.0)).text_color(rgb(color));
    let row = |column: &Column| {
        let is_foreign_key = foreign_keys.contains(&column.name);
        div()
            .relative()
            .flex()
            .items_center()
            .h(props.px(26.0))
            .px(props.px(10.0))
            .child(
                div()
                    .flex()
                    .gap(props.px(4.0))
                    .w(props.px(38.0))
                    .when(column.primary_key, |this| {
                        this.child(icon(KEY, table.color))
                    })
                    .when(is_foreign_key, |this| this.child(icon(LINK, table.color))),
            )
            .child(div().flex_1().child(column.name))
            .child(div().text_color(muted).child(column.sql_type))
            .child(
                props
                    .handle(HandleType::Target, Position::Left)
                    .id(column.name),
            )
            .when(column.primary_key, |this| {
                let handle = props.handle(HandleType::Source, Position::Right);
                this.child(handle.id(column.name).bg(rgb(table.color)))
            })
    };
    div()
        .relative()
        .w(props.px(230.0))
        .text_size(props.px(12.0))
        .text_color(theme.node_text)
        .whitespace_nowrap()
        // a sibling of the handles, because gpui paints a border above the children
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(props.px(6.0))
                .border(props.px(1.0))
                .border_color(if props.selected {
                    rgb(table.color).into()
                } else {
                    theme.node_border.opacity(0.3)
                })
                .bg(theme.node),
        )
        .child(
            div()
                .relative()
                .px(props.px(10.0))
                .py(props.px(6.0))
                .rounded_t(props.px(6.0))
                .bg(rgb(table.color))
                .flex()
                .items_center()
                .gap(props.px(6.0))
                .text_color(white())
                .child(icon(TABLE, 0xffffff))
                .child(table.name),
        )
        .children(table.columns.iter().map(row))
        .into_any_element()
}

/// Marks the columns that relations end at.
fn update_foreign_keys(flow: &mut Flow, cx: &mut Context<Flow>) {
    for table in &TABLES {
        let is_foreign_key = |column: &&'static str| {
            flow.edges().iter().any(|edge| {
                edge.target == table.name && edge.target_handle.as_deref() == Some(*column)
            })
        };
        let names = table.columns.iter().map(|column| column.name);
        let foreign_keys: Vec<_> = names.filter(is_foreign_key).collect();
        flow.update_node_data(
            table.name,
            move |data| data.foreign_keys = foreign_keys.clone(),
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
        let edges = RELATIONS.map(|[source, source_handle, target, target_handle]| {
            options.new_edge(Connection {
                source: source.into(),
                source_handle: Some(source_handle.into()),
                target: target.into(),
                target_handle: Some(target_handle.into()),
            })
        });
        let props = ReactFlowProps {
            default_nodes: Some(nodes.collect()),
            default_edges: Some(edges.into()),
            node_types: [("table".to_string(), Rc::new(table_node) as _)].into(),
            edge_types: [("relation".to_string(), Rc::new(relation) as _)].into(),
            default_edge_options: Some(options),
            connection_line_type: ConnectionLineType::SmoothStep,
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
                            node_color: Some(Rc::new(|node: &Node<TableData>| {
                                Some(rgb(node.data.table.color).into())
                            })),
                            pannable: true,
                            ..MiniMap::new(flow)
                        }
                        .into_any_element()
                    }),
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
