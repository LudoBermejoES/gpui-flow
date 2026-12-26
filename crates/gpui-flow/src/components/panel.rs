use gpui::{AnyElement, App, StyleRefinement, Window, div, prelude::*, px};
use gpui_flow_core::PanelPosition;

/// `<Panel />`: content above the flow at one of its sides or corners.
#[derive(IntoElement)]
pub struct Panel {
    position: PanelPosition,
    style: StyleRefinement,
    children: Vec<AnyElement>,
}

impl Panel {
    pub fn new(position: PanelPosition) -> Self {
        Self {
            position,
            style: StyleRefinement::default(),
            children: Vec::new(),
        }
    }
}

impl ParentElement for Panel {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Styled for Panel {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for Panel {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        use PanelPosition::*;
        let mut content = div().flex_none().m(px(15.0)).occlude();
        content.style().refine(&self.style);

        let area = div().absolute().inset_0().flex();
        let area = match self.position {
            TopLeft | CenterLeft | BottomLeft => area.justify_start(),
            TopCenter | BottomCenter => area.justify_center(),
            TopRight | CenterRight | BottomRight => area.justify_end(),
        };
        let area = match self.position {
            TopLeft | TopCenter | TopRight => area.items_start(),
            CenterLeft | CenterRight => area.items_center(),
            BottomLeft | BottomCenter | BottomRight => area.items_end(),
        };
        area.child(content.children(self.children))
    }
}
