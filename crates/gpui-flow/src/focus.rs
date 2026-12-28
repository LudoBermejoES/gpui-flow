//! The focus of single nodes and edges: tab stops, and the keys and clicks of `NodeWrapper` and
//! `EdgeWrapper`.

use std::collections::HashSet;

use gpui::{Bounds, Context, FocusHandle, Point, Window, point, px, size};
use gpui_flow_core::*;

use crate::{
    EdgeData, Flow, NodeData, Target, TransitionOptions,
    a11y::FocusStop,
    edges::{points_of, reaches},
    flow::RenderedItem,
    handle::{all_handles, node_rect},
};

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    /// The node or edge that has the focus.
    pub(crate) fn focused_element(&self, window: &Window) -> Option<Target> {
        let mut stops = self.focus_stops.iter();
        let (target, _) = stops.find(|(_, handle)| handle.is_focused(window))?;
        Some(target.clone())
    }

    /// Whether the flow, a node or an edge has the focus. What is in a node does not count, so
    /// that keys typed into an input stay there.
    pub(crate) fn has_focus(&self, window: &Window) -> bool {
        self.focus_handle.is_focused(window) || self.focused_element(window).is_some()
    }

    /// The tab stop of the node or edge that a press on `target` focuses.
    pub(crate) fn focus_stop_at(&self, target: &Target) -> Option<FocusHandle> {
        let element = match target {
            Target::Node(_) | Target::Edge(_) => target.clone(),
            Target::Handle(handle) => Target::Node(handle.node_id.clone()),
            Target::EdgeAnchor { edge_id, .. } => Target::Edge(edge_id.clone()),
            Target::Pane | Target::NodesSelection => return None,
        };
        self.focus_stops.get(&element).cloned()
    }

    pub(crate) fn is_focusable(&self, target: &Target) -> bool {
        match target {
            Target::Node(id) => self
                .node_lookup
                .get(id)
                .is_some_and(|node| node.focusable.unwrap_or(self.props.nodes_focusable)),
            Target::Edge(id) => self.edge_lookup.get(id).is_some_and(|edge| {
                edge.focusable
                    .or(self.edge_default(|options| options.focusable))
                    .unwrap_or(self.props.edges_focusable)
            }),
            _ => false,
        }
    }

    fn is_selectable(&self, target: &Target) -> bool {
        match target {
            Target::Node(id) => self
                .node_lookup
                .get(id)
                .is_some_and(|node| self.is_node_selectable(node)),
            Target::Edge(id) => self
                .edge_lookup
                .get(id)
                .is_some_and(|edge| self.is_edge_selectable(&self.resolve_edge(edge))),
            _ => false,
        }
    }

    /// Whether the focused element takes `Escape` for itself.
    pub(crate) fn takes_escape(&self, focused: Option<&Target>) -> bool {
        focused.is_some_and(|target| self.is_selectable(target))
    }

    fn is_hidden(&self, target: &Target) -> bool {
        let node = |id: &str| {
            let node = self.node_lookup.get(id);
            node.is_none_or(|node| node.hidden == Some(true))
        };
        match target {
            Target::Node(id) => node(id),
            Target::Edge(id) => self.edge_lookup.get(id).is_none_or(|edge| {
                let hidden = edge.hidden.or(self.edge_default(|options| options.hidden));
                hidden == Some(true) || node(&edge.source) || node(&edge.target)
            }),
            _ => true,
        }
    }

    /// `onFocus` of `NodeWrapper`: a node that the keyboard focuses wholly outside the view is
    /// centred. By `position` even for a child node, as React Flow does.
    fn show_focused_node(&mut self, window: &Window, cx: &mut Context<Self>) {
        let focused = self.focused_element(window);
        if focused == self.focused || !window.last_input_was_keyboard() {
            return;
        }
        let Some(Target::Node(id)) = focused else {
            return;
        };
        if self.props.disable_keyboard_a11y || !self.props.auto_pan_on_node_focus {
            return;
        }
        let Some(node) = self.node_lookup.get(&id) else {
            return;
        };
        let Dimensions { width, height } = self.dimensions();
        let pane = Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
        };
        let Viewport { x, y, zoom } = self.viewport();
        let within = get_nodes_inside(&self.node_lookup, pane, [x, y, zoom], true, false);
        if within.iter().any(|node| node.id == id) {
            return;
        }
        let Dimensions { width, height } = get_node_dimensions(&**node);
        let XYPosition { x, y } = node.position;
        let center = XYPosition::new(x + width / 2.0, y + height / 2.0);
        self.set_center(center, Some(zoom), TransitionOptions::default(), cx)
            .detach();
    }

    /// Before the draw, so that the focus of an element that is deleted, hidden or no longer
    /// focusable is never lost: the app would hear `on_focus_lost` and the keys be released.
    pub(crate) fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // `NodesSelection` focuses itself when it appears, so that the keys act on the selection
        if std::mem::take(&mut self.focus_selection) && !self.props.disable_keyboard_a11y {
            window.focus(&self.focus_handle, cx);
        }
        if let Some(target) = self.focused_element(window)
            && (self.is_hidden(&target) || !self.is_focusable(&target))
        {
            self.blur_element(window, cx);
        }
        self.show_focused_node(window, cx);
    }

    /// Keeps a tab stop for each drawn element that can take the focus, and returns the elements
    /// to draw for them in the order of the DOM of React Flow: `drawn` has the edges first, then the
    /// nodes, whatever is painted above.
    pub(crate) fn sync_focus_stops<'a>(
        &mut self,
        drawn: impl ExactSizeIterator<Item = &'a RenderedItem>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<FocusStop> {
        let mut targets = Vec::with_capacity(drawn.len() + 1);
        // once, also for an id that two edges have: React Flow only warns about it
        let mut edge_ids = HashSet::new();
        for item in drawn {
            match item {
                RenderedItem::Node { id } => targets.push(Target::Node(id.clone())),
                RenderedItem::Edge { id, .. } => {
                    if edge_ids.insert(id.as_str()) {
                        targets.push(Target::Edge(id.clone()));
                    }
                }
            }
        }
        // React Flow keeps the element of an edge that is being reconnected
        if let Some(id) = self.reconnecting_edge().map(String::as_str)
            && !edge_ids.contains(id)
        {
            let before = self.edges().iter().take_while(|edge| edge.id != *id);
            let before: HashSet<&str> = before.map(|edge| edge.id.as_str()).collect();
            let at = targets.iter().take_while(
                |target| matches!(target, Target::Edge(edge) if before.contains(edge.as_str())),
            );
            targets.insert(at.count(), Target::Edge(id.into()));
        }
        let mut old = std::mem::take(&mut self.focus_stops);
        let mut stops = Vec::with_capacity(targets.len());
        let mut elements = Vec::with_capacity(targets.len());
        for target in targets {
            if !self.is_focusable(&target) {
                elements.push((Some(target), None));
                continue;
            }
            let handle = old.remove(&target);
            let handle = handle.unwrap_or_else(|| cx.focus_handle().tab_stop(true));
            stops.push(handle.clone());
            elements.push((Some(target.clone()), Some(handle.clone())));
            self.focus_stops.insert(target, handle);
        }

        // an element that is not drawn anymore, or that a click has unselected, gives the focus to the flow
        let blurred = self.blur.take();
        let blurred = blurred.and_then(|target| self.focus_stops.get(&target).cloned());
        let gone = old.into_values().find(|handle| handle.is_focused(window));
        let blurred = blurred.filter(|handle| handle.is_focused(window));
        self.focused = self.focused_element(window);
        if let Some(handle) = blurred.or(gone) {
            self.leave(handle.clone());
            self.focused = None;
            let flow = self.focus_handle.clone();
            window.defer(cx, move |window, cx| {
                if window.focused(cx).is_none_or(|focused| focused == handle) {
                    window.focus(&flow, cx);
                }
            });
        }
        self.stop_order.clone_from(&stops);
        // a place in the order for what Tab goes on from and is not there anymore
        if let Some((from, before)) = &self.tab_from
            && !stops.contains(from)
        {
            let after = before
                .iter()
                .rev()
                .find_map(|one| stops.iter().position(|stop| stop == one));
            let at = after.map_or(0, |at| {
                let before = &stops[at];
                let at = elements
                    .iter()
                    .position(|(_, stop)| stop.as_ref() == Some(before));
                at.map_or(0, |at| at + 1)
            });
            elements.insert(at, (None, Some(from.clone().tab_stop(false))));
        }
        elements
    }

    /// Without a screen reader an element is only there to take the focus. Of those far from the
    /// view, Tab can reach only the ones at both ends of the order and beside where it is now, and
    /// gpui paints and searches every one that is drawn. `drawn` is what a press is matched with.
    ///
    /// Several moves of the focus in one update, without a frame between them, can therefore skip
    /// stops that are not drawn.
    pub(crate) fn leave_out_far_stops(
        &self,
        elements: &mut Vec<FocusStop>,
        drawn: &[RenderedItem],
        window: &Window,
    ) {
        if window.is_a11y_active() {
            return;
        }
        elements.retain(|(_, stop)| stop.is_some());
        let from = self.tab_from.as_ref().map(|(from, _)| from);
        let anchors: Vec<usize> = (elements.iter().enumerate())
            .filter(|(_, (_, stop))| {
                let stop = stop.as_ref();
                stop.is_some_and(|stop| stop.is_focused(window) || from == Some(stop))
            })
            .map(|(index, _)| index)
            .collect();
        let near = self.near_view(drawn);
        let count = elements.len();
        let mut index = 0;
        elements.retain(|(target, _)| {
            let at = index;
            index += 1;
            // two, as the place of a gone element takes no focus
            at < 2
                || at + 2 >= count
                || anchors.iter().any(|anchor| anchor.abs_diff(at) <= 2)
                || target.as_ref().is_some_and(|target| near.contains(target))
        });
    }

    /// The elements that a press can reach, by what `target_at` matches it with. Their stops have
    /// to be in the frame by then, or until the next one gpui does not find the focus within the
    /// flow.
    fn near_view(&self, drawn: &[RenderedItem]) -> HashSet<Target> {
        // an element of a custom node can reach out of the node
        const MARGIN: f32 = 100.0;
        let viewport = self.viewport();
        let pane = self.dimensions();
        let view = Bounds {
            origin: point(px(-MARGIN), px(-MARGIN)),
            size: size(
                px(pane.width as f32 + 2.0 * MARGIN),
                px(pane.height as f32 + 2.0 * MARGIN),
            ),
        };
        let shows = |points: &mut dyn Iterator<Item = XYPosition>, width: f64| {
            reaches(points, width, view, Point::default(), viewport)
        };
        let corners = |x: f64, y: f64, width: f64, height: f64| {
            [
                XYPosition::new(x, y),
                XYPosition::new(x + width, y + height),
            ]
        };
        let rect_shows = |rect: Rect| {
            let Rect {
                x,
                y,
                width,
                height,
            } = rect;
            shows(&mut corners(x, y, width, height).into_iter(), 0.0)
        };
        let near = drawn.iter().filter_map(|item| match item {
            RenderedItem::Node { id } => {
                let node = self.node_lookup.get(id)?;
                let at = node.internals.position_absolute;
                let near = rect_shows(node_rect(node))
                    || all_handles(node).any(|handle| {
                        rect_shows(Rect {
                            x: at.x + handle.x,
                            y: at.y + handle.y,
                            width: handle.width,
                            height: handle.height,
                        })
                    });
                near.then(|| Target::Node(id.clone()))
            }
            RenderedItem::Edge {
                id,
                path,
                interaction_width,
                label,
            } => {
                let near = shows(
                    &mut points_of(&path.path),
                    interaction_width.unwrap_or(20.0),
                ) || label.is_some_and(rect_shows)
                    || self.edge_lookup.get(id).is_some_and(|edge| {
                        let radius = self.props.reconnect_radius;
                        let mut anchors = self.edge_anchors(edge).into_iter().flatten();
                        anchors.any(|(_, center)| {
                            rect_shows(Rect {
                                x: center.x - radius,
                                y: center.y - radius,
                                width: 2.0 * radius,
                                height: 2.0 * radius,
                            })
                        })
                    });
                near.then(|| Target::Edge(id.clone()))
            }
        });
        near.collect()
    }

    fn leave(&mut self, from: FocusHandle) {
        let before = self.stop_order.iter().take_while(|stop| **stop != from);
        self.tab_from = Some((from.clone(), before.cloned().collect()));
    }

    /// `blur()` of an element: the focus goes to the flow, Tab goes on from the element.
    fn blur_element(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focused) = window.focused(cx) {
            self.leave(focused);
        }
        window.focus(&self.focus_handle, cx);
    }

    /// Tab and Shift+Tab, which gpui leaves to the app. Returns whether the focus moved.
    pub(crate) fn move_focus(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let before = window.focused(cx);
        let from = self.tab_from.take().map(|(from, _)| from);
        let from = from.filter(|_| self.focus_handle.is_focused(window));
        if let Some(from) = &from {
            window.focus(from, cx);
        }
        if back {
            window.focus_prev(cx);
        } else {
            window.focus_next(cx);
        }
        // without another stop, the focus must not stay on the place of a gone element
        if from.is_some_and(|from| {
            from.is_focused(window) && !self.focus_stops.values().any(|stop| *stop == from)
        }) {
            window.focus(&self.focus_handle, cx);
        }
        window.focused(cx) != before
    }

    /// `elementSelectionKeys` on the focused element. Returns whether the key was taken.
    pub(crate) fn select_by_key(
        &mut self,
        target: &Target,
        unselect: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match target {
            Target::Node(id) => {
                let node = self.node_lookup.get(id);
                if !node.is_some_and(|node| self.is_node_selectable(node)) {
                    return false;
                }
                // `handleNodeClick`, which also selects an unselected node on Escape
                if self.select_clicked_node(id, unselect, cx) {
                    self.blur_element(window, cx);
                }
                true
            }
            Target::Edge(id) => {
                let Some(edge) = self.edge_lookup.get(id) else {
                    return false;
                };
                let edge = self.resolve_edge(edge);
                if !self.is_edge_selectable(&edge) {
                    return false;
                }
                if !unselect {
                    self.add_selected_edges(&[id], cx);
                    return true;
                }
                self.blur_element(window, cx);
                // `unselectNodesAndEdges({ edges: [edge] })`: without `nodes` it takes all of them
                let nodes = get_selection_changes(&self.node_lookup, &HashSet::new());
                let selected = edge.selected == Some(true);
                let changed = selected || !nodes.is_empty();
                self.emit_node_changes(nodes.into_iter().map(NodeChange::Select).collect(), cx);
                if selected {
                    self.unselect_edge(id, cx);
                }
                changed
            }
            _ => false,
        }
    }
}
