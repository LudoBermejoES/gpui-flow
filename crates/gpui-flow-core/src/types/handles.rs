use super::Position;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
