use std::{fmt, sync::Arc};

use crate::types::{Dimensions, EdgeBase, NodeBase, XYPosition};

/// A partial update. The original merges a `Partial<T>` into the element.
pub struct Patch<T>(Arc<dyn Fn(&mut T) + Send + Sync>);

impl<T> Patch<T> {
    pub fn new(patch: impl Fn(&mut T) + Send + Sync + 'static) -> Self {
        Self(Arc::new(patch))
    }

    pub fn apply(&self, value: &mut T) {
        (self.0)(value)
    }
}

impl<T> Clone for Patch<T> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T> fmt::Debug for Patch<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Patch")
    }
}

/// Two patches are equal if one is a clone of the other.
impl<T> PartialEq for Patch<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum NodeChange<D = ()> {
    Dimensions(DimensionChange),
    Position(PositionChange),
    Select(SelectionChange),
    Remove(RemoveChange),
    Add(AddChange<NodeBase<D>>),
    Replace(ReplaceChange<NodeBase<D>>),
    Update(UpdateChange<NodeBase<D>>),
    Data(DataChange<D>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum EdgeChange<D = ()> {
    Select(SelectionChange),
    Remove(RemoveChange),
    Add(AddChange<EdgeBase<D>>),
    Replace(ReplaceChange<EdgeBase<D>>),
    Update(UpdateChange<EdgeBase<D>>),
    Data(DataChange<D>),
}

/// The `type` of a change, see [`Changeset::get_by_type`](crate::Changeset::get_by_type).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ChangeType {
    Dimensions,
    Position,
    Select,
    Remove,
    Add,
    Replace,
    Update,
    Data,
}

/// Which of `width` and `height` of the node to set, not just the measured dimensions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetAttributes {
    /// `true` in the original.
    Both,
    Width,
    Height,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DimensionChange {
    pub id: String,
    pub dimensions: Option<Dimensions>,
    /// Whether the node is currently being resized via the node resizer.
    pub resizing: Option<bool>,
    pub set_attributes: Option<SetAttributes>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PositionChange {
    pub id: String,
    pub position: Option<XYPosition>,
    pub position_absolute: Option<XYPosition>,
    pub dragging: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SelectionChange {
    pub id: String,
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RemoveChange {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AddChange<T> {
    pub id: String,
    pub item: Arc<T>,
    /// Not used by the changeset, just like in the original.
    pub index: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ReplaceChange<T> {
    pub id: String,
    pub item: Arc<T>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UpdateChange<T> {
    pub id: String,
    pub item: Patch<T>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DataChange<D> {
    pub id: String,
    pub data: DataUpdate<D>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum DataUpdate<D> {
    /// Gets merged into the existing data.
    Merge(Patch<D>),
    /// Replaces the existing data.
    Replace(D),
}
