use std::sync::Arc;

use indexmap::IndexMap;

use super::{ChangeType, EdgeChange, ElementChange, NodeChange, apply::apply_changes};
use crate::types::{EdgeBase, NodeBase};

/// A batch of changes to be applied to nodes.
///
/// ```
/// use gpui_flow_core::{NodeBase, NodeChangeset, XYPosition, position_change};
///
/// let nodes = [NodeBase::new("1", XYPosition::default(), ()).into()];
/// let mut changes = NodeChangeset::default();
/// changes.add(position_change("1", XYPosition::new(10.0, 20.0)));
/// let next_nodes = changes.apply_to(&nodes);
/// assert_eq!(next_nodes[0].position, XYPosition::new(10.0, 20.0));
/// ```
pub type NodeChangeset<D = ()> = Changeset<NodeChange<D>>;

/// A batch of changes to be applied to edges.
pub type EdgeChangeset<D = ()> = Changeset<EdgeChange<D>>;

/// Tracks a batch of changes to be applied to either edges or nodes.
#[derive(Clone, Debug)]
pub struct Changeset<C> {
    change_map: IndexMap<String, Vec<C>>,
    /// Add changes are tracked separately, there can only be one per element.
    add_changes: IndexMap<String, C>,
}

// not derived, because that would require `C: Default`
impl<C> Default for Changeset<C> {
    fn default() -> Self {
        Self {
            change_map: IndexMap::new(),
            add_changes: IndexMap::new(),
        }
    }
}

impl<C: ElementChange> Changeset<C> {
    pub fn new(changes: impl IntoIterator<Item = C>) -> Self {
        let mut changeset = Self::default();
        changeset.extend(changes);
        changeset
    }

    /// Queues a change for an element. Use `extend` to queue several.
    pub fn add(&mut self, change: C) {
        let id = change.id().to_owned();
        if change.change_type() == ChangeType::Add {
            self.add_changes.insert(id, change);
        } else {
            self.change_map.entry(id).or_default().push(change);
        }
    }

    /// Removes the first queued change that is equal to the given one.
    pub fn remove(&mut self, change: &C)
    where
        C: PartialEq,
    {
        let id = change.id();
        if change.change_type() == ChangeType::Add {
            if self.add_changes.get(id) == Some(change) {
                self.add_changes.shift_remove(id);
            }
            return;
        }

        let Some(changes) = self.change_map.get_mut(id) else {
            return;
        };
        if let Some(index) = changes.iter().position(|queued| queued == change) {
            changes.remove(index);
        }
        if changes.is_empty() {
            self.change_map.shift_remove(id);
        }
    }

    /// Returns all queued changes for an element, except for the one that adds it.
    pub fn get_for_element(&self, element_id: &str) -> &[C] {
        self.change_map.get(element_id).map_or(&[], Vec::as_slice)
    }

    /// Clears every change for an element.
    pub fn remove_for_element(&mut self, element_id: &str) {
        self.change_map.shift_remove(element_id);
        self.add_changes.shift_remove(element_id);
    }

    pub fn clear(&mut self) {
        self.change_map.clear();
        self.add_changes.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.change_map.is_empty() && self.add_changes.is_empty()
    }

    /// Iterates over all queued changes, starting with the added elements.
    pub fn iter(&self) -> impl Iterator<Item = &C> {
        self.add_changes
            .values()
            .chain(self.change_map.values().flatten())
    }

    /// Returns all elements that are added by this changeset.
    pub fn get_new_elements(&self) -> Vec<Arc<C::Element>> {
        self.add_changes
            .values()
            .filter_map(|change| change.item().cloned())
            .collect()
    }

    /// Returns all queued changes of a given type.
    pub fn get_by_type(&self, change_type: ChangeType) -> Vec<&C> {
        self.iter()
            .filter(|change| change.change_type() == change_type)
            .collect()
    }

    /// Applies the queued changes and returns the new elements.
    /// Elements without changes stay the same `Arc`.
    pub fn apply_to(&self, elements: &[Arc<C::Element>]) -> Vec<Arc<C::Element>> {
        apply_changes(elements, self)
    }
}

impl<C: ElementChange> Extend<C> for Changeset<C> {
    fn extend<I: IntoIterator<Item = C>>(&mut self, changes: I) {
        for change in changes {
            self.add(change);
        }
    }
}

impl<D: Clone> Changeset<NodeChange<D>> {
    pub fn get_for_node(&self, node_id: &str) -> &[NodeChange<D>] {
        self.get_for_element(node_id)
    }

    pub fn remove_for_node(&mut self, node_id: &str) {
        self.remove_for_element(node_id);
    }

    pub fn get_new_nodes(&self) -> Vec<Arc<NodeBase<D>>> {
        self.get_new_elements()
    }
}

impl<D: Clone> Changeset<EdgeChange<D>> {
    pub fn get_for_edge(&self, edge_id: &str) -> &[EdgeChange<D>] {
        self.get_for_element(edge_id)
    }

    pub fn remove_for_edge(&mut self, edge_id: &str) {
        self.remove_for_element(edge_id);
    }

    pub fn get_new_edges(&self) -> Vec<Arc<EdgeBase<D>>> {
        self.get_new_elements()
    }
}
