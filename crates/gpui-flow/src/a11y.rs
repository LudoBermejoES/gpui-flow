//! What a screen reader gets of the flow: roles, names and descriptions as `NodeWrapper`,
//! `EdgeWrapper`, `A11yDescriptions` and `Handle` set them.

use gpui::{
    AnyElement, App, FocusHandle, Pixels, Point, Role, SharedString, Window,
    accesskit::{self, Live},
    div,
    prelude::*,
};
use gpui_flow_core::*;

use crate::{EdgeData, Flow, NodeData, Target, handle::HandleRef};

/// A drawn node or edge, `None` for the place of a gone element in the order of Tab, with its tab
/// stop if it can take the focus.
pub(crate) type FocusStop = (Option<Target>, Option<FocusHandle>);

/// The role of an ARIA name.
fn role_of(name: &str) -> Option<Role> {
    Some(match name {
        "application" => Role::Application,
        "article" => Role::Article,
        "button" => Role::Button,
        "checkbox" => Role::CheckBox,
        "figure" => Role::Figure,
        "gridcell" => Role::GridCell,
        "group" => Role::Group,
        "heading" => Role::Heading,
        "img" => Role::Image,
        "link" => Role::Link,
        "listitem" => Role::ListItem,
        "menuitem" => Role::MenuItem,
        "note" => Role::Note,
        "option" => Role::ListBoxOption,
        "region" => Role::Region,
        "status" => Role::Status,
        "switch" => Role::Switch,
        "tab" => Role::Tab,
        "tooltip" => Role::Tooltip,
        "treeitem" => Role::TreeItem,
        _ => return None,
    })
}

struct Entry {
    id: String,
    kind: &'static str,
    role: Role,
    label: Option<String>,
    description: Option<String>,
    /// In window coordinates, like `handles`.
    bounds: Option<(Point<Pixels>, Point<Pixels>)>,
    handles: Vec<(Point<Pixels>, Point<Pixels>)>,
}

impl<N: NodeData, E: EdgeData> Flow<N, E> {
    /// The texts for screen readers: `aria_label_config` over the defaults.
    pub fn aria_labels(&self) -> AriaLabelConfig {
        merge_aria_label_config(&self.props.aria_label_config)
    }

    fn a11y_entry(
        &self,
        target: &Target,
        labels: &AriaLabelConfig,
        handles: &[(&HandleRef, Point<Pixels>, Point<Pixels>)],
    ) -> Option<Entry> {
        match target {
            Target::Node(id) => {
                let node = self.node_lookup.get(id)?;
                let role = node.aria_role.as_deref().and_then(role_of);
                let at = node.internals.position_absolute;
                let size = get_node_dimensions(&**node);
                let end = XYPosition::new(at.x + size.width, at.y + size.height);
                Some(Entry {
                    id: format!("node-{id}"),
                    kind: "node",
                    // React Flow gives a node that cannot take the focus no role; gpui leaves such
                    // an element out, and with it the name, description and handles
                    role: role.unwrap_or(Role::Group),
                    label: node.aria_label.clone(),
                    description: (!self.props.disable_keyboard_a11y)
                        .then(|| labels.node_a11y_description_default.clone()),
                    bounds: Some((
                        self.flow_to_screen_position(at),
                        self.flow_to_screen_position(end),
                    )),
                    handles: handles
                        .iter()
                        .filter(|(handle, ..)| handle.node_id == *id)
                        .map(|&(_, from, to)| (from, to))
                        .collect(),
                })
            }
            Target::Edge(id) => {
                let edge = self.resolve_edge(self.edge_lookup.get(id)?);
                let role = edge.aria_role.as_deref().and_then(role_of);
                let focusable = self.is_focusable(target);
                let label = match &edge.aria_label {
                    Some(None) => None,
                    Some(Some(label)) if !label.is_empty() => Some(label.clone()),
                    _ => Some(format!("Edge from {} to {}", edge.source, edge.target)),
                };
                let bounds = self.edge_position(&edge).map(|at| {
                    let from =
                        XYPosition::new(at.source_x.min(at.target_x), at.source_y.min(at.target_y));
                    let to =
                        XYPosition::new(at.source_x.max(at.target_x), at.source_y.max(at.target_y));
                    (
                        self.flow_to_screen_position(from),
                        self.flow_to_screen_position(to),
                    )
                });
                Some(Entry {
                    id: format!("edge-{id}"),
                    kind: "edge",
                    role: role.unwrap_or(if focusable { Role::Group } else { Role::Image }),
                    label,
                    description: focusable.then(|| labels.edge_a11y_description_default.clone()),
                    bounds,
                    handles: Vec::new(),
                })
            }
            _ => None,
        }
    }

    /// Empty elements in the order of `stops`, which is that of the DOM of React Flow, so that the
    /// order of Tab is not the order of painting. While a screen reader listens, they are also what
    /// it reads of the nodes and edges, with the message about moved nodes at the end.
    pub(crate) fn focus_elements(
        &self,
        stops: Vec<FocusStop>,
        handles: &[(&HandleRef, Point<Pixels>, Point<Pixels>)],
        window: &mut Window,
        _: &mut App,
    ) -> Vec<AnyElement> {
        let active = window.is_a11y_active();
        let labels = active.then(|| self.aria_labels());
        let scale = f64::from(window.scale_factor());
        let rect = move |(from, to): (Point<Pixels>, Point<Pixels>)| accesskit::Rect {
            x0: f64::from(from.x) * scale,
            y0: f64::from(from.y) * scale,
            x1: f64::from(to.x) * scale,
            y1: f64::from(to.y) * scale,
        };
        let mut elements = Vec::with_capacity(stops.len() + 1);
        for (target, focus) in stops {
            let element = div().when_some(focus.as_ref(), |div, focus| div.track_focus(focus));
            let entry = labels.as_ref().zip(target.as_ref());
            let entry = entry.and_then(|(labels, target)| self.a11y_entry(target, labels, handles));
            let Some(entry) = entry else {
                if focus.is_some() {
                    elements.push(element.into_any_element());
                }
                continue;
            };
            let handle_label = labels
                .as_ref()
                .map(|labels| labels.handle_aria_label.clone());
            let element = element
                .id(SharedString::from(entry.id))
                .role(entry.role)
                .when_some(
                    entry.label.filter(|label| !label.is_empty()),
                    |div, label| div.aria_label(label),
                )
                .when_some(entry.description, |div, text| div.aria_description(text))
                .a11y_synthetic_children(move |builder| {
                    let node = builder.parent_node();
                    node.set_role_description(entry.kind);
                    if let Some(bounds) = entry.bounds {
                        node.set_bounds(rect(bounds));
                    }
                    for (index, bounds) in entry.handles.into_iter().enumerate() {
                        // React's handles have no role or name, those of Svelte and Vue do
                        let mut handle = accesskit::Node::new(Role::Button);
                        handle.set_bounds(rect(bounds));
                        if let Some(label) = &handle_label {
                            handle.set_label(label.clone());
                        }
                        let id = builder.synthetic_node_id(index);
                        builder.push_child(id, handle);
                    }
                });
            elements.push(element.into_any_element());
        }
        if active && !self.props.disable_keyboard_a11y {
            let message = self.aria_live_message.clone();
            let live = div()
                .id("aria-live")
                .role(Role::Label)
                .a11y_synthetic_children(move |builder| {
                    let node = builder.parent_node();
                    node.set_value(message);
                    node.set_live(Live::Assertive);
                    node.set_live_atomic();
                });
            elements.push(live.into_any_element());
        }
        elements
    }
}
