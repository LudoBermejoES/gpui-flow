use std::collections::HashSet;

use indexmap::IndexMap;

use super::SelectionChange;
use crate::types::Element;

/// Changes that select exactly the elements in `selected_ids`.
pub fn get_selection_changes<T: Element>(
    items: &IndexMap<String, T>,
    selected_ids: &HashSet<String>,
) -> Vec<SelectionChange> {
    items
        .values()
        .filter_map(|item| {
            let selected = selected_ids.contains(item.id());
            (item.selected().unwrap_or(false) != selected).then(|| SelectionChange {
                id: item.id().to_owned(),
                selected,
            })
        })
        .collect()
}

/// Changes that deselect the elements in `deselected_ids`, or all of them if it is `None`.
pub fn get_deselection_changes<T: Element>(
    items: &IndexMap<String, T>,
    deselected_ids: Option<&HashSet<String>>,
) -> Vec<SelectionChange> {
    items
        .values()
        .filter(|item| deselected_ids.is_none_or(|ids| ids.contains(item.id())))
        .filter(|item| item.selected() == Some(true))
        .map(|item| SelectionChange {
            id: item.id().to_owned(),
            selected: false,
        })
        .collect()
}
