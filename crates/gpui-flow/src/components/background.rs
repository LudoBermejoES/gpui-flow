use gpui::{
    App, Bounds, Entity, Hsla, Pixels, StyleRefinement, Window, canvas, fill, point, prelude::*,
    px, size,
};
use gpui_flow_core::Viewport;

use crate::{EdgeData, Flow, FlowTheme, NodeData};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackgroundVariant {
    Lines,
    #[default]
    Dots,
    Cross,
}

/// The pattern behind the flow, for [`LayerPosition::Background`](crate::LayerPosition::Background).
#[derive(Clone, Debug, IntoElement)]
pub struct Background {
    pub variant: BackgroundVariant,
    /// Distance between the patterns on each axis.
    pub gap: [f64; 2],
    /// Diameter of the dots or size of the crosses, 1 and 6 by default.
    pub size: Option<f64>,
    pub offset: [f64; 2],
    /// Thickness of lines and crosses, it does not change with the zoom.
    pub line_width: f64,
    pub color: Option<Hsla>,
    pub bg_color: Option<Hsla>,
    /// Look of the layer of the pattern, set with the methods of [`Styled`].
    pub style: StyleRefinement,
    pub viewport: Viewport,
    pub theme: FlowTheme,
}

impl Background {
    pub fn new<N: NodeData, E: EdgeData>(flow: &Entity<Flow<N, E>>, cx: &App) -> Self {
        let flow = flow.read(cx);
        Self {
            variant: BackgroundVariant::Dots,
            gap: [20.0, 20.0],
            size: None,
            offset: [0.0, 0.0],
            line_width: 1.0,
            color: None,
            bg_color: None,
            style: StyleRefinement::default(),
            viewport: flow.viewport(),
            theme: flow.props.theme,
        }
    }

    /// The `patternTransform` of React Flow: the pattern is moved back by the offset and by half
    /// a tile, which is one gap, or the size of a cross.
    fn pattern_translate(&self) -> [f64; 2] {
        [0, 1].map(|axis| {
            let tile = match self.variant {
                BackgroundVariant::Cross => self.mark_size(),
                _ => self.scaled_gap(axis),
            };
            -(self.offset[axis] * self.viewport.zoom + tile / 2.0)
        })
    }

    fn scaled_gap(&self, axis: usize) -> f64 {
        let gap = self.gap[axis] * self.viewport.zoom;
        if gap > 0.0 { gap } else { 1.0 }
    }

    /// Distance between two patterns in pixels, and where the mark of the first one starts, at or
    /// before 0. A mark is a dot, a line without its width or a cross.
    fn axis(&self, axis: usize) -> (f64, f64) {
        let gap = self.scaled_gap(axis);
        let pan = [self.viewport.x, self.viewport.y][axis];
        // lines go through the middle of their tile, dots and crosses start at its corner
        let in_tile = match self.variant {
            BackgroundVariant::Lines => gap / 2.0,
            BackgroundVariant::Dots | BackgroundVariant::Cross => 0.0,
        };
        let start = pan + self.pattern_translate()[axis] + in_tile;
        (gap, start.rem_euclid(gap) - gap)
    }

    fn mark_size(&self) -> f64 {
        let default = match self.variant {
            BackgroundVariant::Cross => 6.0,
            _ => 1.0,
        };
        self.size.filter(|size| *size != 0.0).unwrap_or(default) * self.viewport.zoom
    }

    fn paint(&self, bounds: Bounds<Pixels>, window: &mut Window) {
        // in xyflow `bgColor` is only a default of the stylesheet, which `style` overrides
        if let Some(color) = self.bg_color.filter(|_| self.style.background.is_none()) {
            window.paint_quad(fill(bounds, color));
        }
        let color = self.color.unwrap_or(match self.variant {
            BackgroundVariant::Dots => self.theme.background_dots,
            BackgroundVariant::Lines => self.theme.background_lines,
            BackgroundVariant::Cross => self.theme.background_cross,
        });
        let (width, height) = (
            f64::from(bounds.size.width.as_f32()),
            f64::from(bounds.size.height.as_f32()),
        );
        // gpui rounds both sides of a quad to device pixels. Rounding the size first keeps all
        // marks equal, and marks below one pixel fade instead of disappearing.
        let scale = f64::from(window.scale_factor());
        let snap = |length: f64| (length * scale).round().max(1.0) / scale;
        let marks = |axis: usize, end: f64| {
            let (gap, start) = self.axis(axis);
            (0..)
                .map(move |index| start + gap * f64::from(index))
                .take_while(move |position| *position < end)
        };
        let mut paint = |x: f64, y: f64, w: f64, h: f64, radius: f64, color: Hsla| {
            let bounds = Bounds::new(
                bounds.origin + point(px(x as f32), px(y as f32)),
                size(px(w as f32), px(h as f32)),
            );
            window.paint_quad(fill(bounds, color).corner_radii(px(radius as f32)));
        };

        let mark = self.mark_size();
        let line = snap(self.line_width);
        match self.variant {
            BackgroundVariant::Dots => {
                let size = snap(mark);
                let color = color.opacity((mark * scale).min(1.0).powi(2) as f32);
                // too faint to see, and there can be a million of them
                if color.a < 0.01 {
                    return;
                }
                for y in marks(1, height) {
                    for x in marks(0, width) {
                        paint(x, y, size, size, size / 2.0, color);
                    }
                }
            }
            BackgroundVariant::Lines => {
                for x in marks(0, width + line) {
                    paint(x - line / 2.0, 0.0, line, height, 0.0, color);
                }
                for y in marks(1, height + line) {
                    paint(0.0, y - line / 2.0, width, line, 0.0, color);
                }
            }
            BackgroundVariant::Cross => {
                let inset = (mark - line) / 2.0;
                for y in marks(1, height) {
                    for x in marks(0, width) {
                        paint(x + inset, y, line, mark, 0.0, color);
                        paint(x, y + inset, mark, line, 0.0, color);
                    }
                }
            }
        }
    }
}

impl Styled for Background {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Background {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let style = self.style.clone();
        let mut pattern = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| self.paint(bounds, window),
        );
        pattern.style().refine(&style);
        // `containerStyle` comes after `style` in xyflow, so the layer always covers the pane
        pattern.absolute().top_0().left_0().size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pattern moves and scales with the viewport.
    #[test]
    fn marks_follow_the_viewport() {
        let background = |variant| Background {
            variant,
            gap: [20.0, 50.0],
            size: None,
            offset: [2.0, 0.0],
            line_width: 1.0,
            color: None,
            bg_color: None,
            style: StyleRefinement::default(),
            viewport: Viewport {
                x: 105.0,
                y: -30.0,
                zoom: 2.0,
            },
            theme: FlowTheme::light(),
        };
        // 105 % 40 - 4 = 21 and -30 % 100 = -30, both one gap before the first visible mark
        let lines = background(BackgroundVariant::Lines);
        assert_eq!(
            (lines.axis(0), lines.axis(1)),
            ((40.0, -19.0), (100.0, -30.0))
        );
        let dots = background(BackgroundVariant::Dots);
        assert_eq!(
            (dots.axis(0), dots.axis(1)),
            ((40.0, -39.0), (100.0, -80.0))
        );
        let cross = background(BackgroundVariant::Cross);
        assert_eq!(
            (cross.axis(0), cross.axis(1)),
            ((40.0, -25.0), (100.0, -36.0))
        );
    }

    /// The three cases of `background.spec.ts`, which reads `patternTransform`.
    #[test]
    fn the_pattern_moves_like_in_xyflow() {
        let background = |variant, gap, offset| Background {
            variant,
            gap: [gap, gap],
            size: None,
            offset: [offset, offset],
            line_width: 1.0,
            color: None,
            bg_color: None,
            style: StyleRefinement::default(),
            viewport: Viewport::default(),
            theme: FlowTheme::light(),
        };
        let translate = |variant, gap, offset| background(variant, gap, offset).pattern_translate();
        assert_eq!(
            translate(BackgroundVariant::Dots, 20.0, 0.0),
            [-10.0, -10.0]
        );
        assert_eq!(
            translate(BackgroundVariant::Lines, 100.0, 2.0),
            [-52.0, -52.0]
        );
        assert_eq!(
            translate(BackgroundVariant::Dots, 20.0, -25.0),
            [15.0, 15.0]
        );
    }
}
