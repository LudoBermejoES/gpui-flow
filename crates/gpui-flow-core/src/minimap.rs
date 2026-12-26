//! Geometry of the minimap: the `viewBox` from `MiniMap.tsx` and the pan and zoom
//! math from `packages/system/src/xyminimap`.

use crate::{
    types::{Rect, Viewport, XYPosition},
    utils::get_bounds_of_rects,
};

/// Maps flow coordinates to minimap pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MiniMapView {
    /// Visible part of the flow, in flow coordinates.
    pub view_bb: Rect,
    /// Flow rect that fills the minimap (the svg `viewBox`).
    pub view_box: Rect,
    /// Flow units per pixel before `offset_scale` is added. Panning uses this value.
    pub view_scale: f64,
    pixels_per_unit: f64,
}

impl MiniMapView {
    /// `bounds` are the bounds of the visible nodes, or `None` if there are none.
    pub fn new(
        bounds: Option<Rect>,
        viewport: Viewport,
        flow_size: [f64; 2],
        minimap_size: [f64; 2],
        offset_scale: f64,
    ) -> Self {
        let view_bb = Rect {
            x: -viewport.x / viewport.zoom,
            y: -viewport.y / viewport.zoom,
            width: flow_size[0] / viewport.zoom,
            height: flow_size[1] / viewport.zoom,
        };
        let bounding = bounds.map_or(view_bb, |b| get_bounds_of_rects(b, view_bb));

        let [width, height] = minimap_size;
        let view_scale = (bounding.width / width).max(bounding.height / height);
        let offset = offset_scale * view_scale;
        let view_box = Rect {
            x: bounding.x - (view_scale * width - bounding.width) / 2.0 - offset,
            y: bounding.y - (view_scale * height - bounding.height) / 2.0 - offset,
            width: view_scale * width + offset * 2.0,
            height: view_scale * height + offset * 2.0,
        };
        // svg default `preserveAspectRatio`: uniform scale, centered
        let pixels_per_unit = (width / view_box.width).min(height / view_box.height);
        Self {
            view_bb,
            view_box,
            view_scale,
            pixels_per_unit,
        }
    }

    /// Minimap pixels per flow unit.
    pub fn pixels_per_unit(&self) -> f64 {
        self.pixels_per_unit
    }

    fn letterbox(&self, minimap_size: [f64; 2]) -> [f64; 2] {
        [
            (minimap_size[0] - self.view_box.width * self.pixels_per_unit) / 2.0,
            (minimap_size[1] - self.view_box.height * self.pixels_per_unit) / 2.0,
        ]
    }

    pub fn flow_to_minimap(&self, rect: Rect, minimap_size: [f64; 2]) -> Rect {
        let [dx, dy] = self.letterbox(minimap_size);
        Rect {
            x: (rect.x - self.view_box.x) * self.pixels_per_unit + dx,
            y: (rect.y - self.view_box.y) * self.pixels_per_unit + dy,
            width: rect.width * self.pixels_per_unit,
            height: rect.height * self.pixels_per_unit,
        }
    }

    pub fn minimap_to_flow(&self, point: XYPosition, minimap_size: [f64; 2]) -> XYPosition {
        let [dx, dy] = self.letterbox(minimap_size);
        XYPosition {
            x: (point.x - dx) / self.pixels_per_unit + self.view_box.x,
            y: (point.y - dy) / self.pixels_per_unit + self.view_box.y,
        }
    }
}

/// Viewport after dragging the minimap by `delta` pixels, not yet constrained to
/// the translate extent.
pub fn minimap_pan(
    viewport: Viewport,
    delta: XYPosition,
    view_scale: f64,
    inverse_pan: bool,
) -> Viewport {
    let scale = view_scale * viewport.zoom * if inverse_pan { -1.0 } else { 1.0 };
    Viewport {
        x: viewport.x - delta.x * scale,
        y: viewport.y - delta.y * scale,
        zoom: viewport.zoom,
    }
}

/// Zoom level after a wheel event over the minimap. `delta_y` follows the DOM sign
/// (positive scrolls down), `by_line` is DOM `deltaMode` 1, `pinch` is a ctrl+wheel on macOS.
pub fn minimap_zoom(zoom: f64, delta_y: f64, by_line: bool, pinch: bool, zoom_step: f64) -> f64 {
    let unit = if by_line { 0.05 } else { 0.002 };
    let factor = if pinch { 10.0 } else { 1.0 };
    zoom * 2f64.powf(-delta_y * unit * zoom_step * factor)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f64; 2] = [200.0, 150.0];

    #[test]
    fn view_covers_nodes_and_viewport() {
        let bounds = Rect {
            x: -1000.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let viewport = Viewport {
            x: -100.0,
            y: 0.0,
            zoom: 2.0,
        };
        let view = MiniMapView::new(Some(bounds), viewport, [800.0, 600.0], SIZE, 5.0);

        assert_eq!(
            view.view_bb,
            Rect {
                x: 50.0,
                y: 0.0,
                width: 400.0,
                height: 300.0
            }
        );
        // the bounds span x -1000..450, y 0..300
        assert_eq!(view.view_scale, 7.25);
        assert_eq!(
            view.view_box,
            Rect {
                x: -1036.25,
                y: -430.0,
                width: 1522.5,
                height: 1160.0
            }
        );

        let node = view.flow_to_minimap(bounds, SIZE);
        let back = view.minimap_to_flow(XYPosition::new(node.x, node.y), SIZE);
        assert!((back.x - bounds.x).abs() < 1e-9 && (back.y - bounds.y).abs() < 1e-9);
    }

    #[test]
    fn without_nodes_only_the_viewport_counts() {
        let viewport = Viewport {
            x: -500.0,
            y: -500.0,
            zoom: 1.0,
        };
        let view = MiniMapView::new(None, viewport, [800.0, 600.0], SIZE, 0.0);
        assert_eq!(
            view.view_box,
            Rect {
                x: 500.0,
                y: 500.0,
                width: 800.0,
                height: 600.0
            }
        );
    }

    #[test]
    fn pan_and_zoom() {
        let viewport = Viewport {
            x: 10.0,
            y: 10.0,
            zoom: 2.0,
        };
        let delta = XYPosition::new(5.0, -5.0);
        let panned = minimap_pan(viewport, delta, 4.0, false);
        assert_eq!((panned.x, panned.y, panned.zoom), (-30.0, 50.0, 2.0));
        assert_eq!(minimap_pan(viewport, delta, 4.0, true).x, 50.0);

        assert_eq!(minimap_zoom(1.0, -500.0, false, false, 1.0), 2.0);
        assert_eq!(minimap_zoom(1.0, 20.0, true, false, 1.0), 0.5);
    }
}
