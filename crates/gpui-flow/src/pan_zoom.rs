//! Panning and zooming of the viewport, and its transitions.
//!
//! Nothing here depends on gpui: the view feeds in pointer positions relative to the flow's
//! container and applies the returned viewport.

use std::{sync::Arc, time::Duration};

use futures_channel::oneshot;
use gpui_flow_core::{CoordinateExtent, PanOnScrollMode, Viewport, XYPosition};

/// Which mouse buttons pan the pane. Mirrors `panOnDrag: boolean | number[]`.
#[derive(Clone, Debug, PartialEq)]
pub enum PanOnDrag {
    /// `true` pans with the left and middle button, `false` disables panning.
    Enabled(bool),
    /// Button numbers: 0 left, 1 middle, 2 right.
    Buttons(Vec<u8>),
}

impl PanOnDrag {
    /// Whether panning by dragging is possible at all.
    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::Enabled(false))
    }

    /// Whether a drag with this button pans.
    pub fn allows(&self, button: u8) -> bool {
        match self {
            Self::Enabled(enabled) => *enabled && button <= 1,
            Self::Buttons(buttons) => buttons.contains(&button),
        }
    }
}

/// The settings that decide what a wheel, pinch, drag or double click does.
#[derive(Clone, Debug)]
pub struct PanZoomOptions {
    pub pan_on_drag: PanOnDrag,
    pub pan_on_scroll: bool,
    pub pan_on_scroll_mode: PanOnScrollMode,
    pub pan_on_scroll_speed: f64,
    pub zoom_on_scroll: bool,
    pub zoom_on_pinch: bool,
    pub zoom_on_double_click: bool,
    pub pane_drag_threshold: f64,
    /// `preventScrolling`: without it, the wheel that would zoom is left to what the flow is in.
    /// The wheel with ctrl, which is how browsers report pinches, still zooms.
    pub prevent_scrolling: bool,
}

impl Default for PanZoomOptions {
    fn default() -> Self {
        Self {
            pan_on_drag: PanOnDrag::Enabled(true),
            pan_on_scroll: false,
            pan_on_scroll_mode: PanOnScrollMode::Free,
            pan_on_scroll_speed: 0.5,
            zoom_on_scroll: true,
            zoom_on_pinch: true,
            zoom_on_double_click: true,
            pane_drag_threshold: 1.0,
            prevent_scrolling: true,
        }
    }
}

/// Key and gesture state that `createFilter` reads next to the options.
#[derive(Clone, Copy, Debug, Default)]
pub struct GestureState {
    pub zoom_activation_key_pressed: bool,
    pub pan_activation_key_pressed: bool,
    pub selection_key_pressed: bool,
    pub user_selection_active: bool,
    pub connection_in_progress: bool,
}

/// What a wheel event does to the viewport.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelAction {
    Zoom,
    Pan,
}

impl PanZoomOptions {
    fn effective_pan_on_scroll(&self, state: GestureState) -> bool {
        self.pan_on_scroll || state.pan_activation_key_pressed
    }

    /// Whether the wheel is handled by the pan on scroll of React Flow instead of d3-zoom.
    pub(crate) fn pans_on_scroll(&self, state: GestureState) -> bool {
        self.effective_pan_on_scroll(state)
            && !state.zoom_activation_key_pressed
            && !state.user_selection_active
    }

    /// Whether the flow takes a wheel event, or what it is in gets it.
    pub(crate) fn takes_wheel(&self, state: GestureState, is_pinch: bool) -> bool {
        let listens = self.pan_on_scroll
            || self.zoom_on_scroll
            || self.zoom_on_pinch
            || self.prevent_scrolling;
        self.pans_on_scroll(state) || (listens && (self.prevent_scrolling || is_pinch))
    }

    /// What the wheel does.
    ///
    /// `is_pinch` is also set for the wheel with ctrl, which is how browsers report trackpad pinches.
    pub fn wheel_action(&self, state: GestureState, is_pinch: bool) -> Option<WheelAction> {
        if state.user_selection_active {
            return None;
        }

        let pan_on_scroll = self.effective_pan_on_scroll(state);
        if pan_on_scroll && !state.zoom_activation_key_pressed {
            // this handler replaces d3's own, so the filter below does not apply to it
            return Some(if is_pinch && self.zoom_on_pinch {
                WheelAction::Zoom
            } else {
                WheelAction::Pan
            });
        }

        let zoom_scroll = state.zoom_activation_key_pressed || self.zoom_on_scroll;
        if !self.zoom_on_pinch && is_pinch {
            return None;
        }
        if !zoom_scroll && !pan_on_scroll && !(self.zoom_on_pinch && is_pinch) {
            return None;
        }
        Some(WheelAction::Zoom)
    }

    /// The mouse down branch of `createFilter`: may this press start panning?
    ///
    /// `over_no_pan` is true when the pointer is over an element marked `nopan` (nodes and edges).
    pub fn can_start_pan(
        &self,
        state: GestureState,
        over_no_pan: bool,
        button: u8,
        ctrl: bool,
    ) -> bool {
        let pan_on_drag = if state.pan_activation_key_pressed {
            &PanOnDrag::Enabled(true)
        } else {
            &self.pan_on_drag
        };
        if state.selection_key_pressed || !pan_on_drag.is_enabled() {
            return false;
        }
        // the middle button also pans on top of nodes and edges
        if button == 1 && over_no_pan {
            return pan_on_drag.allows(1);
        }
        if state.user_selection_active || state.connection_in_progress || over_no_pan {
            return false;
        }
        (!ctrl || state.pan_activation_key_pressed) && pan_on_drag.allows(button)
    }
}

/// The change of the zoom for a delta in pixels. A positive `delta_y` scrolls down.
pub fn wheel_delta(delta_y: f64, unit: WheelUnit, pinch_on_mac: bool) -> f64 {
    let unit_factor = match unit {
        WheelUnit::Pixels => 0.002,
        WheelUnit::Lines => 0.05,
        WheelUnit::Pages => 1.0,
    };
    -delta_y * unit_factor * if pinch_on_mac { 10.0 } else { 1.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WheelUnit {
    Pixels,
    Lines,
    Pages,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewportInterpolation {
    /// Zooms out and in again along the way (van Wijk and Nuij), d3's `interpolateZoom`.
    #[default]
    Smooth,
    Linear,
}

/// `PanZoomTransformOptions`
#[derive(Clone, Copy, Debug, Default)]
pub struct TransitionOptions {
    pub duration: Duration,
    pub interpolate: ViewportInterpolation,
    /// Defaults to cubic in-out.
    pub ease: Option<fn(f64) -> f64>,
}

impl TransitionOptions {
    pub fn duration(duration: Duration) -> Self {
        Self {
            duration,
            ..Self::default()
        }
    }
}

fn cubic_in_out(t: f64) -> f64 {
    let t = t * 2.0;
    if t <= 1.0 {
        t * t * t / 2.0
    } else {
        let t = t - 2.0;
        (t * t * t + 2.0) / 2.0
    }
}

#[derive(Clone, Debug)]
struct Transition {
    from: Viewport,
    to: Viewport,
    elapsed: Duration,
    options: TransitionOptions,
    /// Told `true` at the end. Dropped with an interrupted transition.
    done: Option<Arc<oneshot::Sender<bool>>>,
}

#[derive(Clone, Debug)]
struct PointerDrag {
    button: u8,
    start: XYPosition,
    /// The flow position under the pointer, which stays under it while dragging.
    anchor: XYPosition,
    /// The move was reported as started, which with a threshold of 0 is before the pointer moves.
    dragging: bool,
    /// The pointer went further than the threshold, so there is no click.
    moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PanMove {
    /// No drag, or still within `pane_drag_threshold`.
    Idle,
    Moved {
        started: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanEnd {
    pub button: u8,
    /// Whether the move started, so it has to end.
    pub dragged: bool,
    /// False when the pointer stayed within the threshold, so the gesture was a click.
    pub moved: bool,
}

/// `XYPanZoom`: owns the viewport and applies gestures and transitions to it.
#[derive(Clone, Debug)]
pub struct PanZoom {
    viewport: Viewport,
    size: (f64, f64),
    min_zoom: f64,
    max_zoom: f64,
    translate_extent: CoordinateExtent,
    transition: Option<Transition>,
    drag: Option<PointerDrag>,
    wheel: Option<WheelMove>,
}

/// The running wheel gesture.
#[derive(Clone, Debug)]
struct WheelMove {
    at: XYPosition,
    /// The flow position that stays under `at`, also when `translate_extent` shifts it away.
    anchor: XYPosition,
    /// The viewport of the last event.
    left: Viewport,
}

impl PanZoom {
    pub fn new(
        viewport: Viewport,
        min_zoom: f64,
        max_zoom: f64,
        translate_extent: CoordinateExtent,
    ) -> Self {
        let mut this = Self {
            viewport,
            size: (0.0, 0.0),
            min_zoom,
            max_zoom,
            translate_extent,
            transition: None,
            drag: None,
            wheel: None,
        };
        this.viewport.zoom = this.clamp_zoom(viewport.zoom);
        this
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn size(&self) -> (f64, f64) {
        self.size
    }

    pub fn set_size(&mut self, width: f64, height: f64) {
        self.size = (width, height);
    }

    pub fn min_zoom(&self) -> f64 {
        self.min_zoom
    }

    pub fn max_zoom(&self) -> f64 {
        self.max_zoom
    }

    pub fn translate_extent(&self) -> CoordinateExtent {
        self.translate_extent
    }

    /// `setScaleExtent`
    pub fn set_scale_extent(&mut self, min_zoom: f64, max_zoom: f64) {
        self.min_zoom = min_zoom;
        self.max_zoom = max_zoom;
    }

    /// `setTranslateExtent`
    pub fn set_translate_extent(&mut self, extent: CoordinateExtent) {
        self.translate_extent = extent;
    }

    fn clamp_zoom(&self, zoom: f64) -> f64 {
        zoom.min(self.max_zoom).max(self.min_zoom)
    }

    /// d3-zoom's `defaultConstrain`
    fn constrain(&self, viewport: Viewport) -> Viewport {
        let [[left, top], [right, bottom]] = self.translate_extent;
        let shift = |offset: f64, size: f64, min: f64, max: f64| {
            let d0 = -offset / viewport.zoom - min;
            let d1 = (size - offset) / viewport.zoom - max;
            if d1 > d0 {
                (d0 + d1) / 2.0
            } else if d0 < 0.0 {
                d0
            } else {
                d1.max(0.0)
            }
        };
        Viewport {
            x: viewport.x + viewport.zoom * shift(viewport.x, self.size.0, left, right),
            y: viewport.y + viewport.zoom * shift(viewport.y, self.size.1, top, bottom),
            zoom: viewport.zoom,
        }
    }

    fn center(&self) -> XYPosition {
        XYPosition {
            x: self.size.0 / 2.0,
            y: self.size.1 / 2.0,
        }
    }

    fn invert(&self, point: XYPosition) -> XYPosition {
        invert(self.viewport, point)
    }

    /// The viewport at `zoom` that shows the flow position `anchor` at the screen position `at`.
    fn anchored(&self, zoom: f64, at: XYPosition, anchor: XYPosition) -> Viewport {
        self.constrain(Viewport {
            x: at.x - anchor.x * zoom,
            y: at.y - anchor.y * zoom,
            zoom,
        })
    }

    /// Sets the viewport and returns whether it changed. Ends a running transition.
    fn apply(&mut self, viewport: Viewport) -> bool {
        self.transition = None;
        let changed = self.viewport != viewport;
        self.viewport = viewport;
        changed
    }

    fn apply_with(&mut self, viewport: Viewport, options: TransitionOptions) -> bool {
        if options.duration.is_zero() {
            return self.apply(viewport);
        }
        self.transition = Some(Transition {
            from: self.viewport,
            to: viewport,
            elapsed: Duration::ZERO,
            options,
            done: None,
        });
        false
    }

    /// `true` once the running transition reaches its target, at once without one. Fails when
    /// something stops the transition before that.
    pub(crate) fn finished(&mut self) -> oneshot::Receiver<bool> {
        let (done, finished) = oneshot::channel();
        match &mut self.transition {
            Some(transition) => transition.done = Some(Arc::new(done)),
            None => {
                done.send(true).ok();
            }
        }
        finished
    }

    /// Sets the viewport. This ignores the zoom limits and `translate_extent`.
    pub fn set_viewport(&mut self, viewport: Viewport, options: TransitionOptions) -> bool {
        self.apply_with(viewport, options)
    }

    /// `setViewportConstrained`
    pub fn set_viewport_constrained(&mut self, viewport: Viewport) -> bool {
        let viewport = self.constrain(viewport);
        self.apply(viewport)
    }

    /// `scaleTo`: zooms around the center of the pane.
    pub fn scale_to(&mut self, zoom: f64, options: TransitionOptions) -> bool {
        let center = self.center();
        let viewport = self.anchored(self.clamp_zoom(zoom), center, self.invert(center));
        self.apply_with(viewport, options)
    }

    /// `scaleBy`
    pub fn scale_by(&mut self, factor: f64, options: TransitionOptions) -> bool {
        self.scale_to(self.viewport.zoom * factor, options)
    }

    /// Moves by screen pixels and returns whether anything moved.
    pub fn pan_by(&mut self, delta: XYPosition) -> bool {
        if delta.x == 0.0 && delta.y == 0.0 {
            return false;
        }
        self.set_viewport_constrained(Viewport {
            x: self.viewport.x + delta.x,
            y: self.viewport.y + delta.y,
            zoom: self.viewport.zoom,
        })
    }

    /// Zooms around `at` by 2^`delta`, see [`wheel_delta`]. Until [`Self::end_wheel`], the flow
    /// position of the first event stays the anchor while the pointer does not move.
    pub fn wheel_zoom(&mut self, at: XYPosition, delta: f64) -> bool {
        let zoom = self.clamp_zoom(self.viewport.zoom * delta.exp2());
        if self.wheel.is_none() && zoom == self.viewport.zoom {
            return false;
        }
        let anchor = self
            .wheel
            .as_ref()
            .filter(|wheel| wheel.at == at && wheel.left == self.viewport)
            .map_or_else(|| self.invert(at), |wheel| wheel.anchor);
        let viewport = self.anchored(zoom, at, anchor);
        self.wheel = Some(WheelMove {
            at,
            anchor,
            left: viewport,
        });
        self.apply(viewport)
    }

    /// Ends the gesture of [`Self::wheel_zoom`].
    pub fn end_wheel(&mut self) {
        self.wheel = None;
    }

    /// Pan on scroll. Deltas are in pixels, positive ones scroll down and to the right.
    pub fn wheel_pan(
        &mut self,
        mut delta_x: f64,
        mut delta_y: f64,
        shift: bool,
        options: &PanZoomOptions,
    ) -> bool {
        let mode = options.pan_on_scroll_mode;
        // vertical wheels scroll horizontally with shift; macOS already swaps the axes itself
        if !cfg!(target_os = "macos") && shift && mode != PanOnScrollMode::Vertical {
            delta_x = delta_y;
            delta_y = 0.0;
        } else {
            if mode == PanOnScrollMode::Vertical {
                delta_x = 0.0;
            }
            if mode == PanOnScrollMode::Horizontal {
                delta_y = 0.0;
            }
        }
        self.pan_by(XYPosition {
            x: -delta_x * options.pan_on_scroll_speed,
            y: -delta_y * options.pan_on_scroll_speed,
        })
    }

    /// Double click zooms in one step around the pointer, or out with shift.
    pub fn double_click_zoom(&mut self, at: XYPosition, shift: bool) {
        let zoom = self.clamp_zoom(self.viewport.zoom * if shift { 0.5 } else { 2.0 });
        let viewport = self.anchored(zoom, at, self.invert(at));
        self.apply_with(
            viewport,
            TransitionOptions::duration(Duration::from_millis(250)),
        );
    }

    pub fn pan_start(&mut self, at: XYPosition, button: u8) {
        self.transition = None;
        self.drag = Some(PointerDrag {
            button,
            start: at,
            anchor: self.invert(at),
            dragging: false,
            moved: false,
        });
    }

    /// Starts the move of a press before the pointer moves, as a `pane_drag_threshold` of 0 does.
    pub fn start_move(&mut self) {
        if let Some(drag) = &mut self.drag {
            drag.dragging = true;
        }
    }

    pub fn pan_move(&mut self, at: XYPosition, threshold: f64) -> PanMove {
        let Some(drag) = &mut self.drag else {
            return PanMove::Idle;
        };
        let (dx, dy) = (at.x - drag.start.x, at.y - drag.start.y);
        let started = !drag.dragging;
        let past = dx * dx + dy * dy > threshold * threshold;
        if started && !past {
            return PanMove::Idle;
        }
        drag.dragging = true;
        drag.moved |= past;
        let anchor = drag.anchor;
        let viewport = self.anchored(self.viewport.zoom, at, anchor);
        self.apply(viewport);
        PanMove::Moved { started }
    }

    pub fn pan_end(&mut self) -> Option<PanEnd> {
        self.drag.take().map(|drag| PanEnd {
            button: drag.button,
            dragged: drag.dragging,
            moved: drag.moved,
        })
    }

    /// The button of the running pan gesture, including one that has not passed the threshold.
    pub fn pan_button(&self) -> Option<u8> {
        self.drag.as_ref().map(|drag| drag.button)
    }

    pub fn is_dragging(&self) -> bool {
        self.drag.as_ref().is_some_and(|drag| drag.dragging)
    }

    pub fn is_animating(&self) -> bool {
        self.transition.is_some()
    }

    /// Advances a running transition. Returns whether the viewport changed.
    pub fn tick(&mut self, delta: Duration) -> bool {
        let extent = self.size.0.max(self.size.1).max(1.0);
        let center = self.center();
        let Some(transition) = &mut self.transition else {
            return false;
        };
        transition.elapsed += delta;
        let options = transition.options;
        let progress = transition.elapsed.as_secs_f64() / options.duration.as_secs_f64();
        if progress >= 1.0 {
            let (to, done) = (transition.to, transition.done.take());
            let changed = self.apply(to);
            if let Some(done) = done.and_then(Arc::into_inner) {
                done.send(true).ok();
            }
            return changed;
        }
        let progress = options.ease.unwrap_or(cubic_in_out)(progress);

        let view = |viewport: Viewport| {
            let XYPosition { x, y } = invert(viewport, center);
            [x, y, extent / viewport.zoom]
        };
        let (from, to) = (view(transition.from), view(transition.to));
        let [x, y, width] = match options.interpolate {
            ViewportInterpolation::Smooth => interpolate_zoom(from, to, progress),
            ViewportInterpolation::Linear => {
                std::array::from_fn(|i| from[i] * (1.0 - progress) + to[i] * progress)
            }
        };
        let zoom = extent / width;
        self.viewport = Viewport {
            x: center.x - x * zoom,
            y: center.y - y * zoom,
            zoom,
        };
        true
    }
}

fn invert(viewport: Viewport, point: XYPosition) -> XYPosition {
    XYPosition {
        x: (point.x - viewport.x) / viewport.zoom,
        y: (point.y - viewport.y) / viewport.zoom,
    }
}

/// d3-interpolate's `interpolateZoom` with its default rho of √2. Views are `[center x, center y, width]`.
fn interpolate_zoom([x0, y0, w0]: [f64; 3], [x1, y1, w1]: [f64; 3], t: f64) -> [f64; 3] {
    const RHO: f64 = std::f64::consts::SQRT_2;
    const RHO2: f64 = 2.0;
    const RHO4: f64 = 4.0;

    let (dx, dy) = (x1 - x0, y1 - y0);
    let d2 = dx * dx + dy * dy;
    if d2 < 1e-12 {
        let s = (w1 / w0).ln() / RHO;
        return [x0 + t * dx, y0 + t * dy, w0 * (RHO * t * s).exp()];
    }
    let d1 = d2.sqrt();
    let b0 = (w1 * w1 - w0 * w0 + RHO4 * d2) / (2.0 * w0 * RHO2 * d1);
    let b1 = (w1 * w1 - w0 * w0 - RHO4 * d2) / (2.0 * w1 * RHO2 * d1);
    // -asinh(b) equals d3's ln(sqrt(b² + 1) - b), without losing precision for large b
    let (r0, r1) = (-b0.asinh(), -b1.asinh());
    let s = t * (r1 - r0) / RHO;
    let u = w0 / (RHO2 * d1) * (r0.cosh() * (RHO * s + r0).tanh() - r0.sinh());
    [
        x0 + u * dx,
        y0 + u * dy,
        w0 * r0.cosh() / (RHO * s + r0).cosh(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const INFINITE: CoordinateExtent = [[f64::NEG_INFINITY; 2], [f64::INFINITY; 2]];

    fn pos(x: f64, y: f64) -> XYPosition {
        XYPosition { x, y }
    }

    fn pan_zoom(extent: CoordinateExtent) -> PanZoom {
        let viewport = Viewport {
            x: 0.0,
            y: 0.0,
            zoom: 1.0,
        };
        let mut pan_zoom = PanZoom::new(viewport, 0.5, 2.0, extent);
        pan_zoom.set_size(800.0, 600.0);
        pan_zoom
    }

    fn assert_close(a: Viewport, b: Viewport) {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-6;
        assert!(
            close(a.x, b.x) && close(a.y, b.y) && close(a.zoom, b.zoom),
            "{a:?} != {b:?}"
        );
    }

    #[test]
    fn wheel_zoom_keeps_the_point_under_the_pointer_and_respects_limits() {
        let mut pz = pan_zoom(INFINITE);
        pz.pan_by(pos(37.0, -12.0));
        let at = pos(210.0, 140.0);
        let before = pz.invert(at);
        // one wheel notch in Chrome is 100px
        assert!(pz.wheel_zoom(at, wheel_delta(-100.0, WheelUnit::Pixels, false)));
        assert!((pz.viewport().zoom - 2f64.powf(0.2)).abs() < 1e-9);
        let after = pz.invert(at);
        assert!((before.x - after.x).abs() < 1e-9 && (before.y - after.y).abs() < 1e-9);

        assert!(pz.wheel_zoom(at, 10.0));
        assert_eq!(pz.viewport().zoom, 2.0);
        assert!(!pz.wheel_zoom(at, 10.0), "already at the limit");
    }

    #[test]
    fn a_pan_starts_only_past_the_threshold() {
        let mut pz = pan_zoom(INFINITE);
        pz.pan_start(pos(100.0, 100.0), 0);
        assert_eq!(pz.pan_move(pos(101.0, 100.0), 1.0), PanMove::Idle);
        assert_eq!(pz.viewport().x, 0.0);
        assert_eq!(
            pz.pan_move(pos(110.0, 95.0), 1.0),
            PanMove::Moved { started: true }
        );
        assert_eq!(
            pz.pan_move(pos(120.0, 95.0), 1.0),
            PanMove::Moved { started: false }
        );
        assert_eq!((pz.viewport().x, pz.viewport().y), (20.0, -5.0));
        assert_eq!(
            pz.pan_end(),
            Some(PanEnd {
                button: 0,
                dragged: true,
                moved: true
            })
        );

        pz.pan_start(pos(0.0, 0.0), 0);
        assert!(!pz.pan_end().unwrap().dragged);
    }

    #[test]
    fn translate_extent_limits_panning_and_centers_small_content() {
        let mut pz = pan_zoom([[0.0, 0.0], [1000.0, 1000.0]]);
        assert!(!pz.pan_by(pos(50.0, 0.0)));
        pz.pan_by(pos(-900.0, -900.0));
        assert_eq!((pz.viewport().x, pz.viewport().y), (-200.0, -400.0));

        let mut pz = pan_zoom([[0.0, 0.0], [400.0, 300.0]]);
        pz.set_viewport_constrained(Viewport {
            x: 5.0,
            y: 5.0,
            zoom: 1.0,
        });
        assert_close(
            pz.viewport(),
            Viewport {
                x: 200.0,
                y: 150.0,
                zoom: 1.0,
            },
        );
    }

    #[test]
    fn transitions_end_exactly_on_the_target_and_gestures_interrupt_them() {
        for interpolate in [ViewportInterpolation::Smooth, ViewportInterpolation::Linear] {
            let mut pz = pan_zoom(INFINITE);
            let target = Viewport {
                x: -300.0,
                y: 80.0,
                zoom: 1.7,
            };
            let options = TransitionOptions {
                duration: Duration::from_millis(200),
                interpolate,
                ease: None,
            };
            pz.set_viewport(target, options);
            assert_eq!(pz.viewport().zoom, 1.0);
            assert!(pz.tick(Duration::from_micros(1)));
            assert!((pz.viewport().x).abs() < 0.1, "starts at the old viewport");
            pz.tick(Duration::from_micros(199_998));
            assert!((pz.viewport().x - target.x).abs() < 0.1, "approaches it");
            pz.tick(Duration::from_millis(1));
            assert_eq!(pz.viewport(), target);
            assert!(!pz.is_animating());
        }

        let mut pz = pan_zoom(INFINITE);
        pz.double_click_zoom(pos(0.0, 0.0), false);
        assert!(pz.is_animating());
        pz.pan_start(pos(0.0, 0.0), 0);
        assert!(!pz.is_animating());
    }

    #[test]
    fn filter_matches_create_filter() {
        let options = PanZoomOptions::default();
        let idle = GestureState::default();
        assert!(options.can_start_pan(idle, false, 0, false));
        assert!(options.can_start_pan(idle, false, 1, false));
        assert!(!options.can_start_pan(idle, false, 2, false));
        assert!(!options.can_start_pan(idle, true, 0, false), "over a node");
        assert!(options.can_start_pan(idle, true, 1, false), "middle button");
        assert!(!options.can_start_pan(idle, false, 0, true), "ctrl + drag");
        let selecting = GestureState {
            selection_key_pressed: true,
            ..idle
        };
        assert!(!options.can_start_pan(selecting, false, 0, false));

        let right_only = PanZoomOptions {
            pan_on_drag: PanOnDrag::Buttons(vec![2]),
            ..PanZoomOptions::default()
        };
        assert!(!right_only.can_start_pan(idle, false, 0, false));
        assert!(right_only.can_start_pan(idle, false, 2, false));

        assert_eq!(options.wheel_action(idle, false), Some(WheelAction::Zoom));
        let pan = PanZoomOptions {
            pan_on_scroll: true,
            ..PanZoomOptions::default()
        };
        assert_eq!(pan.wheel_action(idle, false), Some(WheelAction::Pan));
        assert_eq!(pan.wheel_action(idle, true), Some(WheelAction::Zoom));
        let zoom_key = GestureState {
            zoom_activation_key_pressed: true,
            ..idle
        };
        assert_eq!(pan.wheel_action(zoom_key, false), Some(WheelAction::Zoom));
        let no_wheel = PanZoomOptions {
            zoom_on_scroll: false,
            zoom_on_pinch: false,
            ..PanZoomOptions::default()
        };
        assert_eq!(no_wheel.wheel_action(idle, false), None);
    }
}
