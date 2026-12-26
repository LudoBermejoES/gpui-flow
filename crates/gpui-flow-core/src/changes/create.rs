//! Shorthands that create a change for a node or an edge. The return type decides on which one:
//! `let change: NodeChange = selection_change("1", true);`

use std::sync::Arc;

use super::{
    AddChange, DataChange, DataUpdate, DimensionChange, EdgeChange, NodeChange, Patch,
    PositionChange, RemoveChange, ReplaceChange, SelectionChange, UpdateChange,
};
use crate::types::{Dimensions, EdgeBase, Element, NodeBase, XYPosition};

pub fn selection_change<C: From<SelectionChange>>(id: impl Into<String>, selected: bool) -> C {
    let id = id.into();
    SelectionChange { id, selected }.into()
}

pub fn position_change<D>(id: impl Into<String>, position: XYPosition) -> NodeChange<D> {
    NodeChange::Position(PositionChange {
        id: id.into(),
        position: Some(position),
        ..Default::default()
    })
}

pub fn dimension_change<D>(id: impl Into<String>, dimensions: Dimensions) -> NodeChange<D> {
    NodeChange::Dimensions(DimensionChange {
        id: id.into(),
        dimensions: Some(dimensions),
        ..Default::default()
    })
}

pub fn remove_change<C: From<RemoveChange>>(id: impl Into<String>) -> C {
    RemoveChange { id: id.into() }.into()
}

pub fn add_change<T: Element, C: From<AddChange<T>>>(item: impl Into<Arc<T>>) -> C {
    let item = item.into();
    AddChange {
        id: item.id().to_owned(),
        item,
        index: None,
    }
    .into()
}

pub fn replace_change<T: Element, C: From<ReplaceChange<T>>>(item: impl Into<Arc<T>>) -> C {
    let item = item.into();
    ReplaceChange {
        id: item.id().to_owned(),
        item,
    }
    .into()
}

pub fn update_change<T, C: From<UpdateChange<T>>>(id: impl Into<String>, item: Patch<T>) -> C {
    let id = id.into();
    UpdateChange { id, item }.into()
}

pub fn data_change<D, C: From<DataChange<D>>>(id: impl Into<String>, data: DataUpdate<D>) -> C {
    let id = id.into();
    DataChange { id, data }.into()
}

macro_rules! impl_from {
    ($($change:ty => $target:ident::$variant:ident),* $(,)?) => {
        $(impl<D> From<$change> for $target<D> {
            fn from(change: $change) -> Self {
                $target::$variant(change)
            }
        })*
    };
}

impl_from! {
    DimensionChange => NodeChange::Dimensions,
    PositionChange => NodeChange::Position,
    SelectionChange => NodeChange::Select,
    RemoveChange => NodeChange::Remove,
    AddChange<NodeBase<D>> => NodeChange::Add,
    ReplaceChange<NodeBase<D>> => NodeChange::Replace,
    UpdateChange<NodeBase<D>> => NodeChange::Update,
    DataChange<D> => NodeChange::Data,
    SelectionChange => EdgeChange::Select,
    RemoveChange => EdgeChange::Remove,
    AddChange<EdgeBase<D>> => EdgeChange::Add,
    ReplaceChange<EdgeBase<D>> => EdgeChange::Replace,
    UpdateChange<EdgeBase<D>> => EdgeChange::Update,
    DataChange<D> => EdgeChange::Data,
}
