use gpui::{IntoElement, Role, div, prelude::*, px};
use gpui_flow_core::PanelPosition;

use super::Panel;
use crate::FlowTheme;

/// The link to React Flow that its authors ask for, see [`FlowProps`](crate::FlowProps).
pub(crate) fn attribution(position: PanelPosition, theme: &FlowTheme) -> impl IntoElement {
    let link = div()
        .id("attribution")
        .debug_selector(|| "attribution".into())
        .role(Role::Link)
        .aria_label("React Flow attribution")
        .px(px(3.0))
        .py(px(2.0))
        .bg(theme.background.opacity(0.5))
        .text_size(px(10.0))
        .text_color(theme.edge_label.opacity(0.6))
        .cursor_pointer()
        .on_click(|_, _, cx| cx.open_url("https://reactflow.dev?utm_source=attribution"))
        .child("React Flow");
    // flush with the pane, unlike other panels
    Panel::new(position).m(px(0.0)).child(link)
}
