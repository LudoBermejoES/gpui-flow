use gpui::{Hsla, LineCap};

/// Look of the line of an edge, its SVG `style` upstream. Lengths are in flow units.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EdgeStyle {
    /// Wins over the colors of the theme, also while the edge is selected.
    pub stroke: Option<Hsla>,
    /// Defaults to 1.
    pub stroke_width: Option<f64>,
    /// Lengths of dashes and gaps in turn: `vec![5.0]` or `vec![8.0, 3.0, 2.0, 3.0]`.
    pub stroke_dasharray: Option<Vec<f64>>,
    /// Shape of the ends of the line and of its dashes, `Butt` by default.
    pub stroke_linecap: Option<LineCap>,
}

impl EdgeStyle {
    /// `{ ...fallback, ...self }`
    pub fn or(self, fallback: &Self) -> Self {
        Self {
            stroke: self.stroke.or(fallback.stroke),
            stroke_width: self.stroke_width.or(fallback.stroke_width),
            stroke_dasharray: self
                .stroke_dasharray
                .or_else(|| fallback.stroke_dasharray.clone()),
            stroke_linecap: self.stroke_linecap.or(fallback.stroke_linecap),
        }
    }
}
