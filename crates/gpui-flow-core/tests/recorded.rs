//! Replays the calls that `tools/system.mjs` recorded with `@xyflow/system`: for the same
//! arguments, the port has to give the same result.

use std::{cell::RefCell, collections::BTreeMap, sync::Arc};

use gpui_flow_core::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

type Node = NodeBase<Value>;
type Edge = EdgeBase<Value>;

#[derive(Deserialize)]
struct Case {
    r#fn: String,
    args: Vec<Value>,
    result: Value,
}

/// Runs all cases of a file and reports the ones that differ, by function.
fn replay(file: &str, run: impl Fn(&str, &Args) -> Value) {
    let path = format!("{}/tests/recorded/{file}", env!("CARGO_MANIFEST_DIR"));
    let cases: Vec<Case> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    assert!(cases.len() > 100);

    let mut failed: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for case in cases {
        let args = Args(case.args);
        let result = run(&case.r#fn, &args);
        if !same(&case.result, &result) {
            let (count, _) = failed.entry(case.r#fn).or_insert_with(|| {
                let args = Value::Array(args.0);
                (
                    0,
                    format!("args {args}\nxyflow {}\nport   {result}", case.result),
                )
            });
            *count += 1;
        }
    }
    let report: Vec<_> = failed
        .iter()
        .map(|(name, (count, first))| format!("{name}: {count} differ, the first one is\n{first}"))
        .collect();
    assert!(report.is_empty(), "{}", report.join("\n\n"));
}

/// Numbers may differ in the last bits. A field that is `null` is the same as a missing one,
/// because `undefined` and `null` both become `None`.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => {
            let (a, b) = (a.as_f64().unwrap(), b.as_f64().unwrap());
            (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
        }
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            let missing = |a: &Map<_, _>, b: &Map<_, _>| {
                a.iter()
                    .any(|(key, value): (&String, &Value)| !value.is_null() && !b.contains_key(key))
            };
            !missing(b, a)
                && a.iter()
                    .all(|(key, value)| same(value, b.get(key).unwrap_or(&Value::Null)))
        }
        _ => a == b,
    }
}

#[test]
fn different_results_are_noticed() {
    assert!(same(&json!({"a": 1, "b": null}), &json!({"a": 1.0})));
    assert!(same(&json!([0.1]), &json!([0.1 + 1e-12])));
    for (a, b) in [
        (json!({"a": 1}), json!({"a": 2})),
        (json!({"a": 1}), json!({})),
        (json!({}), json!({"a": 1})),
        (json!([1, 2]), json!([2, 1])),
        (json!([1]), json!([1, 1])),
        (json!(1.0), json!(1.0001)),
        (json!("a"), json!(null)),
    ] {
        assert!(!same(&a, &b), "{a} {b}");
    }
}

struct Args(Vec<Value>);

impl Args {
    fn get<T: DeserializeOwned>(&self, index: usize) -> T {
        from_json(&self.0[index])
    }

    /// `undefined` at the end is not recorded.
    fn field<T: DeserializeOwned>(&self, index: usize, name: &str) -> Option<T> {
        self.0[index].get(name).map(from_json)
    }
}

fn from_json<T: DeserializeOwned>(json: &Value) -> T {
    T::deserialize(json).unwrap_or_else(|error| panic!("{error}: {json}"))
}

fn to_json(value: impl Serialize) -> Value {
    serde_json::to_value(value).unwrap()
}

/// Collects what is passed to `on_error`.
#[derive(Default)]
struct Errors(RefCell<Vec<(String, String)>>);

impl Errors {
    fn push(&self, id: &str, message: &str) {
        self.0.borrow_mut().push((id.into(), message.into()));
    }
}

/// The commands of a path followed by its numbers.
fn path_tokens(path: &Path) -> Value {
    let text = path.to_string();
    let commands = text.chars().filter(char::is_ascii_uppercase);
    let numbers = text
        .split(|c: char| c.is_ascii_uppercase() || c == ' ' || c == ',')
        .filter(|number| !number.is_empty())
        .map(|number| json!(number.parse::<f64>().unwrap()));
    commands
        .map(|command| json!(command))
        .chain(numbers)
        .collect()
}

mod geometry {
    use super::*;

    fn path(path: EdgePath) -> Value {
        json!({
            "path": path_tokens(&path.path),
            "label": [path.label_x, path.label_y, path.offset_x, path.offset_y],
        })
    }

    fn placement(placement: ToolbarPlacement) -> Value {
        json!({ "anchor": to_json(placement.anchor), "shift": placement.shift })
    }

    fn run(name: &str, args: &Args) -> Value {
        let number = |name| args.field::<f64>(0, name);
        let source_x = || number("sourceX").unwrap();
        let source_y = || number("sourceY").unwrap();
        let target_x = || number("targetX").unwrap();
        let target_y = || number("targetY").unwrap();
        let position = |name| args.field::<Position>(0, name).unwrap();

        match name {
            "getStraightPath" => path(get_straight_path(GetStraightPathParams {
                source_x: source_x(),
                source_y: source_y(),
                target_x: target_x(),
                target_y: target_y(),
            })),
            "getBezierPath" => {
                let default = GetBezierPathParams::default();
                path(get_bezier_path(GetBezierPathParams {
                    source_x: source_x(),
                    source_y: source_y(),
                    source_position: position("sourcePosition"),
                    target_x: target_x(),
                    target_y: target_y(),
                    target_position: position("targetPosition"),
                    curvature: number("curvature").unwrap_or(default.curvature),
                }))
            }
            "getSmoothStepPath" => {
                let default = GetSmoothStepPathParams::default();
                path(get_smooth_step_path(GetSmoothStepPathParams {
                    source_x: source_x(),
                    source_y: source_y(),
                    source_position: position("sourcePosition"),
                    target_x: target_x(),
                    target_y: target_y(),
                    target_position: position("targetPosition"),
                    border_radius: number("borderRadius").unwrap_or(default.border_radius),
                    center_x: number("centerX"),
                    center_y: number("centerY"),
                    offset: number("offset").unwrap_or(default.offset),
                    step_position: number("stepPosition").unwrap_or(default.step_position),
                }))
            }
            "getBezierEdgeCenter" => {
                let n: [f64; 8] = args.get(0);
                let point = |index: usize| XYPosition::new(n[index], n[index + 1]);
                json!(get_bezier_edge_center(
                    point(0),
                    point(2),
                    point(4),
                    point(6)
                ))
            }
            "getEdgeCenter" => json!(get_edge_center(
                XYPosition::new(source_x(), source_y()),
                XYPosition::new(target_x(), target_y()),
            )),
            "clamp" => json!(clamp(args.get(0), args.get(1), args.get(2))),
            "clampPosition" => to_json(clamp_position(args.get(0), args.get(1), args.get(2))),
            "calcAutoPan" => json!(calc_auto_pan(
                args.get(0),
                args.get(1),
                args.get(2),
                args.get(3)
            )),
            "getBoundsOfRects" => to_json(get_bounds_of_rects(args.get(0), args.get(1))),
            "getBoundsOfBoxes" => to_json(get_bounds_of_boxes(args.get(0), args.get(1))),
            "rectToBox" => to_json(rect_to_box(args.get(0))),
            "boxToRect" => to_json(box_to_rect(args.get(0))),
            "getOverlappingArea" => json!(get_overlapping_area(args.get(0), args.get(1))),
            "isRectFullyOverlapped" => json!(is_rect_fully_overlapped(args.get(0), args.get(1))),
            "snapPosition" => to_json(snap_position(args.get(0), args.get(1))),
            "pointToRendererPoint" => {
                let snap_grid = args.get::<bool>(2).then(|| args.get(3));
                to_json(point_to_renderer_point(args.get(0), args.get(1), snap_grid))
            }
            "rendererPointToPoint" => to_json(renderer_point_to_point(args.get(0), args.get(1))),
            "oppositePosition" => to_json(args.get::<Position>(0).opposite()),
            "getViewportForBounds" => to_json(get_viewport_for_bounds(
                args.get(0),
                args.get(1),
                args.get(2),
                args.get(3),
                args.get(4),
                args.get(5),
            )),
            "getNodeToolbarTransform" => placement(get_node_toolbar_placement(
                args.get(0),
                args.get(1),
                args.get(2),
                args.get(3),
                args.get(4),
            )),
            "getEdgeToolbarTransform" => placement(get_edge_toolbar_placement(
                args.get(0),
                args.get(1),
                args.get(2),
                args.get(3),
                args.get(4),
            )),
            _ => panic!("no replay for {name}"),
        }
    }

    #[test]
    fn matches_xyflow() {
        replay("geometry.json", run);
    }
}

mod graph {
    use super::*;

    struct Lookups {
        nodes: NodeLookup<Value>,
        parents: ParentLookup,
        result: AdoptUserNodesReturn,
    }

    fn options(json: &Value) -> UpdateNodesOptions {
        let default = UpdateNodesOptions::default();
        let field = |name| json.get(name);
        UpdateNodesOptions {
            node_origin: field("nodeOrigin").map_or(default.node_origin, from_json),
            node_extent: field("nodeExtent").map_or(default.node_extent, from_json),
            elevate_nodes_on_select: field("elevateNodesOnSelect")
                .map_or(default.elevate_nodes_on_select, from_json),
            z_index_mode: field("zIndexMode").map_or(default.z_index_mode, from_json),
            check_equality: true,
        }
    }

    fn adopt(nodes: &[Arc<Node>], options: &UpdateNodesOptions) -> Lookups {
        let mut lookups = NodeLookup::new();
        let mut parents = ParentLookup::new();
        let result = adopt_user_nodes(nodes, &mut lookups, &mut parents, options);
        Lookups {
            nodes: lookups,
            parents,
            result,
        }
    }

    fn with_origin(node_origin: NodeOrigin) -> UpdateNodesOptions {
        UpdateNodesOptions {
            node_origin,
            ..Default::default()
        }
    }

    fn nodes(args: &Args, index: usize) -> Vec<Arc<Node>> {
        args.get::<Vec<Node>>(index)
            .into_iter()
            .map(Arc::new)
            .collect()
    }

    fn edges(args: &Args, index: usize) -> Vec<Arc<Edge>> {
        args.get::<Vec<Edge>>(index)
            .into_iter()
            .map(Arc::new)
            .collect()
    }

    /// A number stands for the same object as before.
    fn next<T: DeserializeOwned>(json: &Value, previous: &[Arc<T>]) -> Vec<Arc<T>> {
        let items = json.as_array().unwrap().iter();
        items
            .map(|item| match item.as_u64() {
                Some(index) => previous[index as usize].clone(),
                None => Arc::new(from_json(item)),
            })
            .collect()
    }

    fn ids<T: Element>(items: &[Arc<T>]) -> Value {
        json!(items.iter().map(|item| item.id()).collect::<Vec<_>>())
    }

    fn sorted(ids: impl IntoIterator<Item = String>) -> Value {
        let mut ids: Vec<_> = ids.into_iter().collect();
        ids.sort();
        json!(ids)
    }

    fn dump(nodes: &NodeLookup<Value>, parents: &ParentLookup) -> Map<String, Value> {
        let nodes: Vec<_> = nodes
            .iter()
            .map(|(id, node)| {
                json!({
                    "id": id,
                    "measured": to_json(node.measured),
                    "positionAbsolute": to_json(node.internals.position_absolute),
                    "z": node.internals.z,
                    "isParent": node.internals.is_parent,
                    "rootParentIndex": node.internals.root_parent_index,
                    "handleBounds": to_json(&node.internals.handle_bounds),
                })
            })
            .collect();
        let parents: Vec<_> = parents.iter().collect();
        Map::from_iter([
            ("nodes".into(), json!(nodes)),
            ("parents".into(), json!(parents)),
        ])
    }

    fn adopted(lookups: Lookups) -> Value {
        let mut dump = dump(&lookups.nodes, &lookups.parents);
        let result = lookups.result;
        dump.insert("nodesInitialized".into(), json!(result.nodes_initialized));
        dump.insert("hasSelectedNodes".into(), json!(result.has_selected_nodes));
        dump.insert("updatedNodes".into(), sorted(result.updated_nodes));
        dump.into()
    }

    /// Only the changes that the library makes itself.
    fn change(change: &NodeChange<Value>) -> Value {
        match change {
            NodeChange::Position(change) => json!({
                "id": change.id, "type": "position", "position": to_json(change.position),
            }),
            NodeChange::Dimensions(change) => json!({
                "id": change.id, "type": "dimensions", "dimensions": to_json(change.dimensions),
                "setAttributes": change.set_attributes.map(|set| set == SetAttributes::Both),
            }),
            change => panic!("{change:?}"),
        }
    }

    fn updates(json: &Value) -> Vec<InternalNodeUpdate> {
        let update = |update: &Value| {
            let id: String = from_json(&update["id"]);
            let handles = |r#type| {
                let handles = update["handles"].as_array().unwrap().iter();
                let handles = handles.map(|handle| {
                    let mut handle = handle.clone();
                    handle["nodeId"] = json!(id);
                    from_json::<HandleBounds>(&handle)
                });
                handles.filter(|handle| handle.r#type == r#type).collect()
            };
            InternalNodeUpdate {
                dimensions: from_json(update),
                handle_bounds: NodeHandleBounds {
                    source: handles(HandleType::Source),
                    target: handles(HandleType::Target),
                },
                force: from_json(&update["force"]),
                id,
            }
        };
        json.as_array().unwrap().iter().map(update).collect()
    }

    fn connections(lookup: &ConnectionLookup) -> Value {
        let entries: Vec<_> = lookup
            .iter()
            .map(|(key, connections)| json!([key, connections.iter().collect::<Vec<_>>()]))
            .collect();
        json!(entries)
    }

    fn run(name: &str, args: &Args) -> Value {
        let errors = Errors::default();
        let on_error = |id: &str, message: &str| errors.push(id, message);
        let default = UpdateNodesOptions::default();

        match name {
            "adoptUserNodes" => adopted(adopt(&nodes(args, 0), &options(&args.0[1]))),
            "adoptUserNodes again" => {
                let options = options(&args.0[2]);
                let nodes = nodes(args, 0);
                let mut lookups = adopt(&nodes, &options);
                let next = next(&args.0[1], &nodes);
                lookups.result =
                    adopt_user_nodes(&next, &mut lookups.nodes, &mut lookups.parents, &options);
                adopted(lookups)
            }
            "updateAbsolutePositions" => {
                let mut lookups = adopt(&nodes(args, 0), &options(&args.0[1]));
                update_absolute_positions(
                    &mut lookups.nodes,
                    &mut lookups.parents,
                    &options(&args.0[2]),
                );
                dump(&lookups.nodes, &lookups.parents).into()
            }
            "updateNodeInternals" => {
                let options = options(&args.0[2]);
                let mut lookups = adopt(&nodes(args, 0), &options);
                let result = update_node_internals(
                    &updates(&args.0[1]),
                    &mut lookups.nodes,
                    &mut lookups.parents,
                    options.node_origin,
                    options.node_extent,
                    options.z_index_mode,
                );
                let mut dump = dump(&lookups.nodes, &lookups.parents);
                let changes: Vec<_> = result.changes.iter().map(change).collect();
                dump.insert("changes".into(), json!(changes));
                dump.insert("updatedInternals".into(), json!(result.updated_internals));
                dump.insert("updatedNodes".into(), sorted(result.updated_nodes));
                dump.into()
            }
            "handleExpandParent" => {
                let node_origin = args.get(2);
                let lookups = adopt(&nodes(args, 0), &with_origin(node_origin));
                let children: Vec<_> = args.0[1]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|child| ParentExpandChild {
                        id: from_json(&child["id"]),
                        parent_id: from_json(&child["parentId"]),
                        rect: from_json(&child["rect"]),
                    })
                    .collect();
                let changes =
                    handle_expand_parent(&children, &lookups.nodes, &lookups.parents, node_origin);
                json!(changes.iter().map(change).collect::<Vec<_>>())
            }
            "getNodesInside" => {
                let lookups = adopt(&nodes(args, 0), &default);
                let inside = get_nodes_inside(
                    &lookups.nodes,
                    args.get(1),
                    args.get(2),
                    args.get(3),
                    args.get(4),
                );
                json!(inside.iter().map(|node| &node.id).collect::<Vec<_>>())
            }
            "getNodesBounds" => {
                let nodes = nodes(args, 0);
                let chosen: Vec<String> = args.get(1);
                let node_origin = args.get(2);
                to_json(if args.get(3) {
                    let lookups = adopt(&nodes, &with_origin(node_origin));
                    let chosen = chosen.iter().map(|id| NodeOrId::Id(id));
                    get_nodes_bounds(chosen, node_origin, Some(&lookups.nodes))
                } else {
                    let chosen = nodes.iter().filter(|node| chosen.contains(&node.id));
                    let chosen = chosen.map(|node| NodeOrId::Node(node));
                    get_nodes_bounds(chosen, node_origin, None)
                })
            }
            "getInternalNodesBounds" => {
                let lookups = adopt(&nodes(args, 0), &default);
                let nodes = lookups.nodes.values();
                to_json(get_internal_nodes_bounds(
                    nodes.filter(|node| node.hidden != Some(true)),
                ))
            }
            "fitViewport" => {
                let lookups = adopt(&nodes(args, 0), &default);
                let chosen: Option<Vec<Value>> = args.field(3, "nodes");
                let options = FitViewOptionsBase {
                    padding: args.field(3, "padding"),
                    include_hidden_nodes: args.field(3, "includeHiddenNodes").unwrap(),
                    min_zoom: args.field(3, "minZoom"),
                    max_zoom: args.field(3, "maxZoom"),
                    nodes: chosen
                        .map(|nodes| nodes.iter().map(|node| from_json(&node["id"])).collect()),
                };
                to_json(fit_viewport(
                    &lookups.nodes,
                    args.get(1),
                    args.get(2),
                    0.5,
                    2.0,
                    &options,
                ))
            }
            "calculateNodePosition" => {
                let node_origin = args.get(3);
                let lookups = adopt(&nodes(args, 0), &with_origin(node_origin));
                let position = calculate_node_position(
                    &args.get::<String>(1),
                    args.get(2),
                    &lookups.nodes,
                    node_origin,
                    args.get(4),
                    Some(&on_error),
                )
                .unwrap();
                json!({
                    "position": to_json(position.position),
                    "positionAbsolute": to_json(position.position_absolute),
                    "errors": errors.0.take(),
                })
            }
            "evaluateAbsolutePosition" => to_json(evaluate_absolute_position(
                args.get(1),
                args.get(2),
                &args.get::<String>(3),
                &adopt(&nodes(args, 0), &default).nodes,
                args.get(4),
            )),
            "changeParentNode" => {
                let node_origin = args.get(3);
                to_json(change_parent_node(
                    &args.get::<String>(1),
                    &adopt(&nodes(args, 0), &with_origin(node_origin)).nodes,
                    args.get::<Option<String>>(2).as_deref(),
                    node_origin,
                ))
            }
            "getElementsToRemove" => {
                let removed = get_elements_to_remove(
                    &args.get(2),
                    &args.get(3),
                    &nodes(args, 0),
                    &edges(args, 1),
                );
                json!({ "nodes": ids(&removed.nodes), "edges": ids(&removed.edges) })
            }
            "getOutgoers" => ids(&get_outgoers(
                &args.get::<String>(0),
                &nodes(args, 1),
                &edges(args, 2),
            )),
            "getIncomers" => ids(&get_incomers(
                &args.get::<String>(0),
                &nodes(args, 1),
                &edges(args, 2),
            )),
            "getConnectedEdges" => ids(&get_connected_edges(&nodes(args, 0), &edges(args, 1))),
            "getEdgePosition" | "getElevatedEdgeZIndex" | "isEdgeVisible" => {
                let options = UpdateNodesOptions {
                    z_index_mode: ZIndexMode::Auto,
                    ..default
                };
                let lookup = adopt(&nodes(args, 0), &options).nodes;
                let edge: Edge = args.get(1);
                let (source_node, target_node) = (&lookup[&edge.source], &lookup[&edge.target]);
                match name {
                    "getEdgePosition" => {
                        let position = get_edge_position(GetEdgePositionParams {
                            id: &edge.id,
                            source_node,
                            source_handle: edge.source_handle.as_deref(),
                            target_node,
                            target_handle: edge.target_handle.as_deref(),
                            connection_mode: args.get(2),
                            on_error: Some(&on_error),
                        });
                        let position = position.map(|position| {
                            json!({
                                "sourceX": position.source_x,
                                "sourceY": position.source_y,
                                "targetX": position.target_x,
                                "targetY": position.target_y,
                                "sourcePosition": to_json(position.source_position),
                                "targetPosition": to_json(position.target_position),
                            })
                        });
                        json!({ "position": position, "errors": errors.0.take() })
                    }
                    "getElevatedEdgeZIndex" => json!(get_elevated_edge_z_index(
                        source_node,
                        target_node,
                        args.get(2),
                        edge.z_index.unwrap_or(0),
                        args.get(3),
                        args.get(4),
                    )),
                    _ => {
                        let pane = Dimensions {
                            width: args.get(2),
                            height: args.get(3),
                        };
                        json!(is_edge_visible(source_node, target_node, pane, args.get(4)))
                    }
                }
            }
            "getHandlePosition" => {
                let handle: Option<HandleBounds> = args.get(1);
                to_json(get_handle_position(
                    &adopt(&nodes(args, 0), &default).nodes[0],
                    handle.as_ref(),
                    args.get(2),
                    args.get(3),
                ))
            }
            "updateConnectionLookup" => {
                let mut lookup = ConnectionLookup::new();
                let mut edge_lookup = EdgeLookup::new();
                let edges = edges(args, 0);
                update_connection_lookup(&mut lookup, &mut edge_lookup, &edges);
                let before = lookup.clone();
                let updated = update_connection_lookup(
                    &mut lookup,
                    &mut edge_lookup,
                    &next(&args.0[1], &edges),
                );
                let diff = |a: &ConnectionLookup, b: &ConnectionLookup| {
                    let of = |lookup: &ConnectionLookup| lookup.get("a").cloned();
                    let mut result = vec![];
                    handle_connection_change(
                        &of(a).unwrap_or_default(),
                        &of(b).unwrap_or_default(),
                        |connections| result = connections,
                    );
                    to_json(result)
                };
                let source = Some(HandleType::Source);
                json!({
                    "before": connections(&before),
                    "after": connections(&lookup),
                    "updatedEdges": sorted(updated),
                    "connected": diff(&lookup, &before),
                    "disconnected": diff(&before, &lookup),
                    "sources":
                        to_json(get_connections_from_lookup(&lookup, "a", source, Some("h1"))),
                })
            }
            "getEdgeId" => json!(get_edge_id(&args.get(0))),
            "addEdge" => {
                let options = AddEdgeOptions {
                    on_error: Some(&on_error),
                    ..Default::default()
                };
                let edges = add_edge(args.get::<Connection>(0), &edges(args, 1), options);
                json!({ "edges": elements(&edges), "errors": errors.0.take() })
            }
            "reconnectEdge" => {
                let options = ReconnectEdgeOptions {
                    should_replace_id: args.get(3),
                    on_error: Some(&on_error),
                    ..Default::default()
                };
                let old_edge: Edge = args.get(0);
                let edges = reconnect_edge(&old_edge, args.get(1), &edges(args, 2), options);
                json!({ "edges": elements(&edges), "errors": errors.0.take() })
            }
            _ => panic!("no replay for {name}"),
        }
    }

    #[test]
    fn matches_xyflow() {
        replay("graph.json", run);
    }
}

fn elements<T: Serialize>(elements: &[Arc<T>]) -> Value {
    elements.iter().map(|element| to_json(&**element)).collect()
}

mod changes {
    use super::*;

    /// `{ ...value, ...fields }`
    fn merge(value: &mut Value, fields: &Value) {
        for (key, field) in fields.as_object().unwrap() {
            value[key] = field.clone();
        }
    }

    fn patch<T: Serialize + DeserializeOwned + 'static>(fields: &Value) -> Patch<T> {
        let fields = fields.clone();
        Patch::new(move |element: &mut T| {
            let mut json = to_json(&*element);
            merge(&mut json, &fields);
            *element = from_json(&json);
        })
    }

    /// The changes that nodes and edges have in common.
    fn change<T, C>(json: &Value) -> C
    where
        T: Serialize + DeserializeOwned + 'static,
        C: From<SelectionChange>
            + From<RemoveChange>
            + From<AddChange<T>>
            + From<ReplaceChange<T>>
            + From<UpdateChange<T>>
            + From<DataChange<Value>>,
    {
        let id: String = from_json(&json["id"]);
        let item = || Arc::new(from_json(&json["item"]));
        match json["type"].as_str().unwrap() {
            "select" => selection_change(id, from_json(&json["selected"])),
            "remove" => remove_change(id),
            "add" => C::from(AddChange {
                id,
                item: item(),
                index: json.get("index").map(from_json),
            }),
            "replace" => C::from(ReplaceChange { id, item: item() }),
            "update" => update_change(id, patch::<T>(&json["item"])),
            "data" if json.get("replace").is_some() => {
                data_change(id, DataUpdate::Replace(json["data"].clone()))
            }
            "data" => {
                let fields = json["data"].clone();
                let merge = Patch::new(move |data: &mut Value| merge(data, &fields));
                data_change(id, DataUpdate::Merge(merge))
            }
            r#type => panic!("{type}"),
        }
    }

    fn node_change(json: &Value) -> NodeChange<Value> {
        let id = from_json(&json["id"]);
        let field = |name| json.get(name);
        match json["type"].as_str().unwrap() {
            "dimensions" => DimensionChange {
                id,
                dimensions: field("dimensions").map(from_json),
                resizing: field("resizing").map(from_json),
                set_attributes: match field("setAttributes") {
                    Some(Value::Bool(true)) => Some(SetAttributes::Both),
                    Some(Value::String(side)) if side == "width" => Some(SetAttributes::Width),
                    Some(Value::String(_)) => Some(SetAttributes::Height),
                    _ => None,
                },
            }
            .into(),
            "position" => PositionChange {
                id,
                position: field("position").map(from_json),
                position_absolute: None,
                dragging: field("dragging").map(from_json),
            }
            .into(),
            _ => change::<Node, _>(json),
        }
    }

    fn changeset<C>(args: &Args, change: impl Fn(&Value) -> C) -> Value
    where
        C: ElementChange + PartialEq + Clone,
        C::Element: Serialize + DeserializeOwned,
    {
        let elements: Vec<_> = args.get::<Vec<C::Element>>(0);
        let elements: Vec<_> = elements.into_iter().map(Arc::new).collect();
        let changes: Vec<C> = args.0[1].as_array().unwrap().iter().map(change).collect();

        let mut changeset = Changeset::new(changes.clone());
        for index in args.get::<Vec<usize>>(2) {
            changeset.remove(&changes[index]);
        }
        if let Some(id) = args.get::<Option<String>>(3) {
            changeset.remove_for_element(&id);
        }

        let index = |change: &C| changes.iter().position(|other| other == change).unwrap();
        let types = [
            ChangeType::Dimensions,
            ChangeType::Position,
            ChangeType::Select,
            ChangeType::Remove,
            ChangeType::Add,
            ChangeType::Replace,
            ChangeType::Update,
            ChangeType::Data,
        ];
        let by_type = types.map(|r#type| {
            let changes = changeset.get_by_type(r#type).into_iter();
            changes.map(index).collect::<Vec<_>>()
        });
        json!({
            "queued": changeset.iter().map(index).collect::<Vec<_>>(),
            "byType": by_type,
            "empty": changeset.is_empty(),
            "elements": super::elements(&changeset.apply_to(&elements)),
        })
    }

    fn run(name: &str, args: &Args) -> Value {
        match name {
            "NodeChangeset" => changeset(args, node_change),
            "EdgeChangeset" => changeset(args, change::<Edge, EdgeChange<Value>>),
            "getSelectionChanges" | "getDeselectionChanges" => {
                let nodes = args.get::<Vec<Node>>(0).into_iter();
                let nodes = nodes.map(|node| (node.id.clone(), node)).collect();
                let chosen = args.get::<Option<_>>(1);
                let changes = if name == "getSelectionChanges" {
                    get_selection_changes(&nodes, &chosen.unwrap())
                } else {
                    get_deselection_changes(&nodes, chosen.as_ref())
                };
                changes
                    .iter()
                    .map(|SelectionChange { id, selected }| {
                        json!({ "id": id, "type": "select", "selected": selected })
                    })
                    .collect()
            }
            _ => panic!("no replay for {name}"),
        }
    }

    #[test]
    fn matches_xyflow() {
        replay("changes.json", run);
    }
}
