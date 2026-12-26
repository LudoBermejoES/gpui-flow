use std::{collections::HashSet, sync::Arc};

use super::{
    ChangeType, Changeset, DataChange, DataUpdate, EdgeChange, EdgeChangeset, NodeChange,
    NodeChangeset, SetAttributes,
};
use crate::types::{EdgeBase, Element, NodeBase};

/// A change that a [`Changeset`] can hold: [`NodeChange`] or [`EdgeChange`].
pub trait ElementChange {
    type Element: Element + Clone;

    /// Id of the element that changes.
    fn id(&self) -> &str;
    fn change_type(&self) -> ChangeType;
    /// The new element of an `add` or `replace` change.
    fn item(&self) -> Option<&Arc<Self::Element>>;
    /// Applies a change that is not `add`, `remove` or `replace` to the element.
    fn apply(&self, element: &mut Self::Element);
}

pub fn apply_node_changes<D: Clone>(
    nodes: &[Arc<NodeBase<D>>],
    node_changes: &NodeChangeset<D>,
) -> Vec<Arc<NodeBase<D>>> {
    node_changes.apply_to(nodes)
}

pub fn apply_edge_changes<D: Clone>(
    edges: &[Arc<EdgeBase<D>>],
    edge_changes: &EdgeChangeset<D>,
) -> Vec<Arc<EdgeBase<D>>> {
    edge_changes.apply_to(edges)
}

pub(super) fn apply_changes<C: ElementChange>(
    previous_elements: &[Arc<C::Element>],
    changes: &Changeset<C>,
) -> Vec<Arc<C::Element>> {
    let added_elements = changes.get_new_elements();
    let mut added_ids: HashSet<&str> = added_elements.iter().map(|element| element.id()).collect();
    let mut new_elements = Vec::with_capacity(previous_elements.len() + added_elements.len());

    for element in previous_elements {
        added_ids.remove(element.id());
        new_elements.extend(apply_element_changes(element, changes));
    }

    // added elements that already exist are skipped
    for element in &added_elements {
        if added_ids.contains(element.id()) {
            new_elements.extend(apply_element_changes(element, changes));
        }
    }

    new_elements
}

/// Returns `None` if the element gets removed.
fn apply_element_changes<C: ElementChange>(
    element: &Arc<C::Element>,
    changes: &Changeset<C>,
) -> Option<Arc<C::Element>> {
    let mut updated_element = element.clone();

    for change in changes.get_for_element(element.id()) {
        match change.change_type() {
            // remove takes precedence
            ChangeType::Remove => return None,
            ChangeType::Replace => {
                if let Some(item) = change.item() {
                    updated_element = item.clone();
                }
            }
            _ => change.apply(Arc::make_mut(&mut updated_element)),
        }
    }

    Some(updated_element)
}

fn apply_data_change<D: Clone>(data: &mut D, change: &DataChange<D>) {
    match &change.data {
        DataUpdate::Merge(patch) => patch.apply(data),
        DataUpdate::Replace(new_data) => *data = new_data.clone(),
    }
}

impl<D: Clone> ElementChange for NodeChange<D> {
    type Element = NodeBase<D>;

    fn id(&self) -> &str {
        match self {
            NodeChange::Dimensions(change) => &change.id,
            NodeChange::Position(change) => &change.id,
            NodeChange::Select(change) => &change.id,
            NodeChange::Remove(change) => &change.id,
            NodeChange::Add(change) => &change.id,
            NodeChange::Replace(change) => &change.id,
            NodeChange::Update(change) => &change.id,
            NodeChange::Data(change) => &change.id,
        }
    }

    fn change_type(&self) -> ChangeType {
        match self {
            NodeChange::Dimensions(_) => ChangeType::Dimensions,
            NodeChange::Position(_) => ChangeType::Position,
            NodeChange::Select(_) => ChangeType::Select,
            NodeChange::Remove(_) => ChangeType::Remove,
            NodeChange::Add(_) => ChangeType::Add,
            NodeChange::Replace(_) => ChangeType::Replace,
            NodeChange::Update(_) => ChangeType::Update,
            NodeChange::Data(_) => ChangeType::Data,
        }
    }

    fn item(&self) -> Option<&Arc<NodeBase<D>>> {
        match self {
            NodeChange::Add(change) => Some(&change.item),
            NodeChange::Replace(change) => Some(&change.item),
            _ => None,
        }
    }

    fn apply(&self, node: &mut NodeBase<D>) {
        match self {
            NodeChange::Select(change) => node.selected = Some(change.selected),
            NodeChange::Position(change) => {
                if let Some(position) = change.position {
                    node.position = position;
                }
                if change.dragging.is_some() {
                    node.dragging = change.dragging;
                }
            }
            NodeChange::Dimensions(change) => {
                if let Some(dimensions) = change.dimensions {
                    node.measured = Some(dimensions.into());

                    if let Some(SetAttributes::Both | SetAttributes::Width) = change.set_attributes
                    {
                        node.width = Some(dimensions.width);
                    }
                    if let Some(SetAttributes::Both | SetAttributes::Height) = change.set_attributes
                    {
                        node.height = Some(dimensions.height);
                    }
                }
                if change.resizing.is_some() {
                    node.resizing = change.resizing;
                }
            }
            NodeChange::Update(change) => change.item.apply(node),
            NodeChange::Data(change) => apply_data_change(&mut node.data, change),
            NodeChange::Remove(_) | NodeChange::Add(_) | NodeChange::Replace(_) => {}
        }
    }
}

impl<D: Clone> ElementChange for EdgeChange<D> {
    type Element = EdgeBase<D>;

    fn id(&self) -> &str {
        match self {
            EdgeChange::Select(change) => &change.id,
            EdgeChange::Remove(change) => &change.id,
            EdgeChange::Add(change) => &change.id,
            EdgeChange::Replace(change) => &change.id,
            EdgeChange::Update(change) => &change.id,
            EdgeChange::Data(change) => &change.id,
        }
    }

    fn change_type(&self) -> ChangeType {
        match self {
            EdgeChange::Select(_) => ChangeType::Select,
            EdgeChange::Remove(_) => ChangeType::Remove,
            EdgeChange::Add(_) => ChangeType::Add,
            EdgeChange::Replace(_) => ChangeType::Replace,
            EdgeChange::Update(_) => ChangeType::Update,
            EdgeChange::Data(_) => ChangeType::Data,
        }
    }

    fn item(&self) -> Option<&Arc<EdgeBase<D>>> {
        match self {
            EdgeChange::Add(change) => Some(&change.item),
            EdgeChange::Replace(change) => Some(&change.item),
            _ => None,
        }
    }

    fn apply(&self, edge: &mut EdgeBase<D>) {
        match self {
            EdgeChange::Select(change) => edge.selected = Some(change.selected),
            EdgeChange::Update(change) => change.item.apply(edge),
            EdgeChange::Data(change) => apply_data_change(&mut edge.data, change),
            EdgeChange::Remove(_) | EdgeChange::Add(_) | EdgeChange::Replace(_) => {}
        }
    }
}
