use crate::types::{HandleType, Padding, PaddingWithUnit};

/// Default padding used by `fit_viewport` when none is provided.
pub const DEFAULT_FIT_VIEW_PADDING: Padding = Padding::All(PaddingWithUnit::Percent(5.0));

/// The DOM names of the keys that select the focused node or edge, `Escape` unselects it.
pub const ELEMENT_SELECTION_KEYS: [&str; 3] = ["Enter", " ", "Escape"];

/// Messages of the errors that this crate reports to `on_error`, by their id.
pub mod error_messages {
    use super::HandleType;

    pub fn error003(node_type: &str) -> String {
        format!("Node type \"{node_type}\" not found. Using fallback type \"default\".")
    }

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

    pub fn error009(marker_type: &str) -> String {
        format!("Marker type \"{marker_type}\" doesn't exist.")
    }

    pub fn error011(edge_type: &str) -> String {
        format!("Edge type \"{edge_type}\" not found. Using fallback type \"default\".")
    }

    pub fn error012(id: &str) -> String {
        format!(
            "Node with id \"{id}\" does not exist, it may have been removed. This can happen when a node is deleted before the \"onNodeClick\" handler is called."
        )
    }

    pub fn error015() -> String {
        "It seems that you are trying to drag a node that is not initialized. Please use onNodesChange as explained in the docs.".into()
    }

    pub fn error016(id: &str) -> String {
        format!(
            "Edge with id \"{id}\" does not exist, it may have been removed. This can happen when an edge is deleted before the \"onEdgeClick\" handler is called."
        )
    }
}

/// Writes the message after a key moved a node: direction, then x and y of its new position.
pub type AriaLiveMessage = std::sync::Arc<dyn Fn(&str, i64, i64) -> String + Send + Sync>;

macro_rules! aria_label_config {
    ($($(#[$doc:meta])* $name:ident: $type:ty = $default:expr,)*) => {
        /// The texts for screen readers.
        #[derive(Clone)]
        pub struct AriaLabelConfig {
            $($(#[$doc])* pub $name: $type,)*
        }

        /// The texts that replace those of [`AriaLabelConfig`].
        #[derive(Clone, Default)]
        pub struct PartialAriaLabelConfig {
            $($(#[$doc])* pub $name: Option<$type>,)*
        }

        impl Default for AriaLabelConfig {
            /// `defaultAriaLabelConfig`
            fn default() -> Self {
                Self {
                    $($name: $default,)*
                }
            }
        }

        /// The defaults with what `partial` replaces.
        pub fn merge_aria_label_config(partial: &PartialAriaLabelConfig) -> AriaLabelConfig {
            let default = AriaLabelConfig::default();
            AriaLabelConfig {
                $($name: partial.$name.clone().unwrap_or(default.$name),)*
            }
        }
    };
}

aria_label_config! {
    node_a11y_description_default: String = "Press enter or space to select a node. You can then use the arrow keys to move the node around. Press delete to remove it and escape to cancel.".into(),
    /// Like in React Flow, no node refers to it: without keyboard accessibility nodes have no
    /// description.
    node_a11y_description_keyboard_disabled: String = "Press enter or space to select a node. Press delete to remove it and escape to cancel.".into(),
    node_a11y_description_aria_live_message: AriaLiveMessage = std::sync::Arc::new(|direction, x, y| {
        format!("Moved selected node {direction}. New position, x: {x}, y: {y}")
    }),
    edge_a11y_description_default: String = "Press enter or space to select an edge. You can then press delete to remove it or escape to cancel.".into(),
    controls_aria_label: String = "Control Panel".into(),
    controls_zoom_in_aria_label: String = "Zoom In".into(),
    controls_zoom_out_aria_label: String = "Zoom Out".into(),
    controls_fit_view_aria_label: String = "Fit View".into(),
    controls_interactive_aria_label: String = "Toggle Interactivity".into(),
    minimap_aria_label: String = "Mini Map".into(),
    handle_aria_label: String = "Handle".into(),
}
