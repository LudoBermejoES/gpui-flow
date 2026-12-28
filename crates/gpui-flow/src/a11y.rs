//! What a screen reader gets of the flow: roles, names and descriptions as `NodeWrapper`,
//! `EdgeWrapper`, `A11yDescriptions` and `Handle` set them.

use std::collections::HashMap;

use gpui::{
    AnyElement, FocusHandle, Pixels, Point, Role, SharedString, Window,
    accesskit::{self, Live},
    div,
    prelude::*,
};
use gpui_flow_core::*;

use crate::{EdgeData, Flow, NodeData, Target};

/// A drawn node or edge, `None` for the place of a gone element in the order of Tab, with its tab
/// stop if it can take the focus.
pub(crate) type FocusStop = (Option<Target>, Option<FocusHandle>);

/// The corners of the drawn handles by the id of their node, in window coordinates.
pub(crate) type HandleRects = HashMap<String, Vec<(Point<Pixels>, Point<Pixels>)>>;

/// The role of an ARIA name. `none` and `presentation` have none, like an unknown name.
fn role_of(name: &str) -> Option<Role> {
    Some(match name {
        "alert" => Role::Alert,
        "alertdialog" => Role::AlertDialog,
        "application" => Role::Application,
        "article" => Role::Article,
        "banner" => Role::Banner,
        "button" => Role::Button,
        "cell" => Role::Cell,
        "checkbox" => Role::CheckBox,
        "columnheader" => Role::ColumnHeader,
        "combobox" => Role::ComboBox,
        "complementary" => Role::Complementary,
        "contentinfo" => Role::ContentInfo,
        "definition" => Role::Definition,
        "dialog" => Role::Dialog,
        "directory" => Role::List,
        "document" => Role::Document,
        "feed" => Role::Feed,
        "figure" => Role::Figure,
        "form" => Role::Form,
        "grid" => Role::Grid,
        "gridcell" => Role::GridCell,
        "group" => Role::Group,
        "heading" => Role::Heading,
        "img" => Role::Image,
        "link" => Role::Link,
        "list" => Role::List,
        "listbox" => Role::ListBox,
        "listitem" => Role::ListItem,
        "log" => Role::Log,
        "main" => Role::Main,
        "marquee" => Role::Marquee,
        "math" => Role::Math,
        "menu" => Role::Menu,
        "menubar" => Role::MenuBar,
        "menuitem" => Role::MenuItem,
        "menuitemcheckbox" => Role::MenuItemCheckBox,
        "menuitemradio" => Role::MenuItemRadio,
        "navigation" => Role::Navigation,
        "note" => Role::Note,
        "option" => Role::ListBoxOption,
        "progressbar" => Role::ProgressIndicator,
        "radio" => Role::RadioButton,
        "radiogroup" => Role::RadioGroup,
        "region" => Role::Region,
        "row" => Role::Row,
        "rowgroup" => Role::RowGroup,
        "rowheader" => Role::RowHeader,
        "scrollbar" => Role::ScrollBar,
        "search" => Role::Search,
        "searchbox" => Role::SearchInput,
        "separator" => Role::Splitter,
        "slider" => Role::Slider,
        "spinbutton" => Role::SpinButton,
        "status" => Role::Status,
        "switch" => Role::Switch,
        "tab" => Role::Tab,
        "table" => Role::Table,
        "tablist" => Role::TabList,
        "tabpanel" => Role::TabPanel,
        "term" => Role::Term,
        "textbox" => Role::TextInput,
        "timer" => Role::Timer,
        "toolbar" => Role::Toolbar,
        "tooltip" => Role::Tooltip,
        "tree" => Role::Tree,
        "treegrid" => Role::TreeGrid,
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
    /// What a sighted user reads in it. gpui leaves plain text out of the tree.
    text: Option<SharedString>,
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
        handles: &mut HandleRects,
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
                    // the built-in group does not draw its label
                    text: (node.r#type.as_deref() != Some("group"))
                        .then(|| node.data.label())
                        .flatten(),
                    bounds: Some((
                        self.flow_to_screen_position(at),
                        self.flow_to_screen_position(end),
                    )),
                    handles: handles.remove(id).unwrap_or_default(),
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
                    text: None,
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
        mut handles: HandleRects,
        window: &Window,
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
            let entry =
                entry.and_then(|(labels, target)| self.a11y_entry(target, labels, &mut handles));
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
                    if let Some(text) = entry.text {
                        let mut label = accesskit::Node::new(Role::Label);
                        label.set_value(text.to_string());
                        if let Some(bounds) = entry.bounds {
                            label.set_bounds(rect(bounds));
                        }
                        let id = builder.synthetic_node_id("text");
                        builder.push_child(id, label);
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `AriaRole` of React, without `none` and `presentation`.
    #[test]
    fn every_role_of_aria_has_one_of_gpui() {
        let names = "alert alertdialog application article banner button cell checkbox \
            columnheader combobox complementary contentinfo definition dialog directory document \
            feed figure form grid gridcell group heading img \
            link list listbox listitem log main marquee math \
            menu menubar menuitem menuitemcheckbox menuitemradio navigation note option \
            progressbar radio radiogroup region row rowgroup rowheader scrollbar \
            search searchbox separator slider spinbutton status switch tab \
            table tablist tabpanel term textbox timer toolbar tooltip \
            tree treegrid treeitem";
        for name in names.split_whitespace() {
            assert!(role_of(name).is_some(), "{name}");
        }
        assert_eq!(role_of("presentation"), None);
    }
}
