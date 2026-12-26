use crate::types::{HandleType, Padding, PaddingWithUnit};

/// Default padding used by `fit_viewport` when none is provided.
pub const DEFAULT_FIT_VIEW_PADDING: Padding = Padding::All(PaddingWithUnit::Percent(5.0));

/// Messages of the errors that this crate reports to `on_error`, by their id.
pub mod error_messages {
    use super::HandleType;

    pub fn error005() -> String {
        "Only child nodes can use a parent extent.".into()
    }

    pub fn error006() -> String {
        "Can't create edge. An edge needs a source and a target.".into()
    }

    pub fn error007(id: &str) -> String {
        format!("The old edge with id={id} does not exist.")
    }

    pub fn error008(handle_type: HandleType, handle_id: Option<&str>, edge_id: &str) -> String {
        format!(
            "Couldn't create edge for {} handle id: \"{}\", edge id: {edge_id}.",
            handle_type.as_str(),
            handle_id.unwrap_or("null"),
        )
    }

    pub fn error015() -> String {
        "It seems that you are trying to drag a node that is not initialized. Please use onNodesChange as explained in the docs.".into()
    }
}
