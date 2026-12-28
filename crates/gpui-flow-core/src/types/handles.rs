use super::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "lowercase")
)]
pub enum HandleType {
    Source,
    Target,
}

impl HandleType {
    pub fn as_str(self) -> &'static str {
        match self {
            HandleType::Source => "source",
            HandleType::Target => "target",
        }
    }
}

/// Measured position and size of a handle relative to the node.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(
    feature = "serde",
    derive(serde::Serialize, serde::Deserialize),
    serde(rename_all = "camelCase")
)]
pub struct HandleBounds {
    pub id: Option<String>,
    pub node_id: String,
    pub x: f64,
    pub y: f64,
    pub position: Position,
    pub r#type: HandleType,
    pub width: f64,
    pub height: f64,
}
