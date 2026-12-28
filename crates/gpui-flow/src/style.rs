//! Styles in flow units, which gpui does not know.

use gpui::{
    AbsoluteLength, DefiniteLength, Div, Length, Pixels, StyleRefinement, div, prelude::*, px,
};

/// A style whose pixels are flow units, at a zoom. gpui scales lengths in rem on its own, because
/// nodes and labels are laid out with a scaled rem size.
pub(crate) fn scaled(style: &StyleRefinement, zoom: f32) -> StyleRefinement {
    let mut style = style.clone();
    let pixels = |length: &mut Pixels| *length *= zoom;
    let absolute = |length: &mut Option<AbsoluteLength>| {
        if let Some(AbsoluteLength::Pixels(length)) = length {
            pixels(length);
        }
    };
    let definite = |length: &mut Option<DefiniteLength>| {
        if let Some(DefiniteLength::Absolute(AbsoluteLength::Pixels(length))) = length {
            pixels(length);
        }
    };
    let any = |length: &mut Option<Length>| {
        if let Some(Length::Definite(DefiniteLength::Absolute(AbsoluteLength::Pixels(length)))) =
            length
        {
            pixels(length);
        }
    };
    for edges in [&mut style.inset, &mut style.margin] {
        any(&mut edges.top);
        any(&mut edges.right);
        any(&mut edges.bottom);
        any(&mut edges.left);
    }
    for size in [&mut style.size, &mut style.min_size, &mut style.max_size] {
        any(&mut size.width);
        any(&mut size.height);
    }
    any(&mut style.flex_basis);
    definite(&mut style.padding.top);
    definite(&mut style.padding.right);
    definite(&mut style.padding.bottom);
    definite(&mut style.padding.left);
    definite(&mut style.gap.width);
    definite(&mut style.gap.height);
    absolute(&mut style.border_widths.top);
    absolute(&mut style.border_widths.right);
    absolute(&mut style.border_widths.bottom);
    absolute(&mut style.border_widths.left);
    absolute(&mut style.corner_radii.top_left);
    absolute(&mut style.corner_radii.top_right);
    absolute(&mut style.corner_radii.bottom_left);
    absolute(&mut style.corner_radii.bottom_right);
    absolute(&mut style.text.font_size);
    definite(&mut style.text.line_height);
    for shadow in style.box_shadow.iter_mut().flatten() {
        pixels(&mut shadow.offset.x);
        pixels(&mut shadow.offset.y);
        pixels(&mut shadow.blur_radius);
        pixels(&mut shadow.spread_radius);
    }
    style
}

/// Takes the background and the border out of a style and returns an element that paints them, for
/// the first child. gpui paints the border of an element above its children, where it would cover
/// the handles of a node. The border still takes up its space in `style`.
pub(crate) fn take_frame(style: &mut StyleRefinement) -> Div {
    let mut frame = div().absolute();
    let widths = &style.border_widths;
    // absolute children start inside of the border
    let outside = |width: &Option<AbsoluteLength>| {
        let width = DefiniteLength::from(width.unwrap_or(px(0.0).into()));
        Some(Length::from(-width))
    };
    let refinement = frame.style();
    refinement.inset.top = outside(&widths.top);
    refinement.inset.right = outside(&widths.right);
    refinement.inset.bottom = outside(&widths.bottom);
    refinement.inset.left = outside(&widths.left);
    refinement.border_widths = widths.clone();
    refinement.corner_radii = style.corner_radii.clone();
    refinement.background = style.background.take();
    refinement.border_color = style.border_color.take();
    refinement.border_style = style.border_style.take();
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::rems;

    #[test]
    fn only_pixels_are_scaled() {
        let style = StyleRefinement::default()
            .w(px(10.0))
            .h_full()
            .p(px(4.0))
            .m_auto()
            .border_2()
            .rounded(rems(1.0))
            .text_size(px(12.0));
        let expected = StyleRefinement::default()
            .w(px(20.0))
            .h_full()
            .p(px(8.0))
            .m_auto()
            .border(px(4.0))
            .rounded(rems(1.0))
            .text_size(px(24.0));
        assert_eq!(scaled(&style, 2.0), expected);
    }
}
