//! Port of `packages/system/src/utils/{node,edge}-toolbar.ts`.
//!
//! The original returns a CSS transform whose second part is a percentage of the
//! toolbar's own size. gpui has no such transform, so the anchor point and that
//! fraction are returned and [`ToolbarPlacement::origin`] combines them once the
//! toolbar has been measured.

use crate::types::{Align, Position, Rect, Viewport, XYPosition};

/// Both the anchor and the toolbar are in screen pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ToolbarPlacement {
    pub anchor: XYPosition,
    /// Fraction of the toolbar's own width and height to shift back by.
    pub shift: [f64; 2],
}

impl ToolbarPlacement {
    /// Top left corner of a toolbar of the given size.
    pub fn origin(&self, width: f64, height: f64) -> XYPosition {
        XYPosition {
            x: self.anchor.x - self.shift[0] * width,
            y: self.anchor.y - self.shift[1] * height,
        }
    }
}

pub fn get_node_toolbar_placement(
    node: Rect,
    viewport: Viewport,
    position: Position,
    offset: f64,
    align: Align,
) -> ToolbarPlacement {
    let along = match align {
        Align::Start => 0.0,
        Align::Center => 0.5,
        Align::End => 1.0,
    };
    // `fx`/`fy` pick the point on the node, in fractions of its size
    let (fx, fy, dx, dy, shift) = match position {
        Position::Top => (along, 0.0, 0.0, -offset, [along, 1.0]),
        Position::Bottom => (along, 1.0, 0.0, offset, [along, 0.0]),
        Position::Left => (0.0, along, -offset, 0.0, [1.0, along]),
        Position::Right => (1.0, along, offset, 0.0, [0.0, along]),
    };
    ToolbarPlacement {
        anchor: XYPosition {
            x: (node.x + node.width * fx) * viewport.zoom + viewport.x + dx,
            y: (node.y + node.height * fy) * viewport.zoom + viewport.y + dy,
        },
        shift,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignX {
    Left,
    #[default]
    Center,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AlignY {
    Top,
    #[default]
    Center,
    Bottom,
}

/// `x` and `y` are flow coordinates. The original undoes the viewport scale with
/// `scale(1 / zoom)`; here the point is projected to the screen instead.
pub fn get_edge_toolbar_placement(
    x: f64,
    y: f64,
    viewport: Viewport,
    align_x: AlignX,
    align_y: AlignY,
) -> ToolbarPlacement {
    ToolbarPlacement {
        anchor: XYPosition {
            x: x * viewport.zoom + viewport.x,
            y: y * viewport.zoom + viewport.y,
        },
        shift: [
            match align_x {
                AlignX::Left => 0.0,
                AlignX::Center => 0.5,
                AlignX::Right => 1.0,
            },
            match align_y {
                AlignY::Top => 0.0,
                AlignY::Center => 0.5,
                AlignY::Bottom => 1.0,
            },
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: Viewport = Viewport {
        x: 5.0,
        y: 7.0,
        zoom: 2.0,
    };

    #[test]
    fn node_toolbar_sits_outside_the_node() {
        let node = Rect {
            x: 10.0,
            y: 20.0,
            width: 100.0,
            height: 50.0,
        };
        let origin = |position, align| {
            get_node_toolbar_placement(node, VIEWPORT, position, 10.0, align).origin(40.0, 20.0)
        };
        assert_eq!(
            origin(Position::Top, Align::Center),
            XYPosition::new(105.0, 17.0)
        );
        assert_eq!(
            origin(Position::Bottom, Align::Start),
            XYPosition::new(25.0, 157.0)
        );
        assert_eq!(
            origin(Position::Left, Align::End),
            XYPosition::new(-25.0, 127.0)
        );
        assert_eq!(
            origin(Position::Right, Align::Center),
            XYPosition::new(235.0, 87.0)
        );
    }

    #[test]
    fn edge_toolbar_does_not_scale() {
        let placement =
            get_edge_toolbar_placement(10.0, 20.0, VIEWPORT, AlignX::Center, AlignY::Bottom);
        assert_eq!(placement.origin(40.0, 20.0), XYPosition::new(5.0, 27.0));
    }
}
