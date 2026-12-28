//! A flowchart editor: shapes as custom nodes, a palette to add them, toolbars, resizing, and
//! `Yes`/`No` labels for the branches of a decision. Double click a shape to edit its text.
//!
//! `cargo run -p gpui-flow --example flowchart`

use std::{ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, ClipboardItem, Context, ElementInputHandler, Entity,
    EntityInputHandler, EventEmitter, FocusHandle, Focusable, HighlightStyle, Hsla, KeyDownEvent,
    MouseButton, MouseDownEvent, PathBuilder, Pixels, Point, SharedString, StyledText, TextLayout,
    UTF16Selection, UnderlineStyle, WeakEntity, Window, WindowOptions, canvas, div, fill, point,
    prelude::*, px, quad, relative, rgb, rgba, size, svg,
};
use gpui_flow::{
    AlignY, Background, Connection, ConnectionLineType, ConnectionMode, Controls,
    DefaultEdgeOptions, Dimensions, Edge, EdgeMarker, EdgeMarkerType, EdgeToolbar, FlowEvent,
    FlowProps, HandleType, LayerPosition, LayerRenderer, MarkerType, Node, NodeData, NodeProps,
    NodeResizeControl, NodeToolbar, Panel, PanelPosition, Position, ResizeBoundaries, Viewport,
    XY_RESIZER_HANDLE_POSITIONS, XYPosition, get_edge_id, snap_position,
};

type Flow = gpui_flow::Flow<Shape>;

const ACCENT: u32 = 0x3367d9;
const GRID: [f64; 2] = [10.0, 10.0];
/// How far the sides of a parallelogram lean, as a part of its width.
const SKEW: f32 = 0.15;

// --- shapes ---

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Terminal,
    Process,
    Decision,
    Data,
}

impl Kind {
    const ALL: [Self; 4] = [Self::Terminal, Self::Process, Self::Decision, Self::Data];

    fn name(self) -> &'static str {
        match self {
            Self::Terminal => "Start / End",
            Self::Process => "Process",
            Self::Decision => "Decision",
            Self::Data => "Data",
        }
    }

    fn icon(self) -> &'static [u8] {
        match self {
            Self::Terminal => include_bytes!("../icons/circle.svg"),
            Self::Process => include_bytes!("../icons/rectangle-horizontal.svg"),
            Self::Decision => include_bytes!("../icons/diamond.svg"),
            Self::Data => include_bytes!("../icons/parallelogram.svg"),
        }
    }

    fn fill(self) -> Hsla {
        rgb(match self {
            Self::Terminal => 0xdcf5e3,
            Self::Process => 0xe3edfd,
            Self::Decision => 0xfff1cc,
            Self::Data => 0xf0e4fb,
        })
        .into()
    }

    fn size(self) -> (f64, f64) {
        match self {
            Self::Decision => (160.0, 100.0),
            _ => (160.0, 50.0),
        }
    }

    fn paint(self, bounds: Bounds<Pixels>, color: Hsla, width: Pixels, window: &mut Window) {
        let radius = match self {
            Self::Terminal => bounds.size.height.min(bounds.size.width) / 2.0,
            _ => px(0.0),
        };
        // a stroke is centered on its path, the border of a quad is inside
        let inner = bounds.inset(width / 2.0);
        let at = |x: f32, y: f32| inner.origin + point(inner.size.width * x, inner.size.height * y);
        let corners = match self {
            Self::Terminal | Self::Process => {
                let style = Default::default();
                window.paint_quad(quad(bounds, radius, self.fill(), width, color, style));
                return;
            }
            Self::Decision => [at(0.5, 0.0), at(1.0, 0.5), at(0.5, 1.0), at(0.0, 0.5)],
            Self::Data => [
                at(SKEW, 0.0),
                at(1.0, 0.0),
                at(1.0 - SKEW, 1.0),
                at(0.0, 1.0),
            ],
        };
        for (mut path, color) in [
            (PathBuilder::fill(), self.fill()),
            (PathBuilder::stroke(width), color),
        ] {
            path.add_polygon(&corners, true);
            if let Ok(path) = path.build() {
                window.paint_path(path, color);
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Shape {
    kind: Kind,
    label: SharedString,
}

impl NodeData for Shape {
    fn label(&self) -> Option<SharedString> {
        Some(self.label.clone())
    }
}

fn shape(id: &str, kind: Kind, label: &'static str, x: f64, y: f64) -> Node<Shape> {
    let (width, height) = kind.size();
    let label = label.into();
    Node {
        r#type: Some("shape".into()),
        width: Some(width),
        height: Some(height),
        ..Node::new(id, XYPosition { x, y }, Shape { kind, label })
    }
}

fn render_shape(
    props: NodeProps<Shape>,
    input: Option<Entity<LabelInput>>,
    cx: &mut App,
) -> AnyElement {
    let kind = props.node.data.kind;
    let color = if props.selected {
        rgb(ACCENT).into()
    } else {
        props.theme.node_border
    };
    let border = props.px(1.5);
    let label = match input {
        Some(input) => input.update(cx, |input, cx| input.element(cx)),
        None => div()
            .w_full()
            .text_center()
            .child(props.node.data.label.clone())
            .into_any_element(),
    };
    // Every side has one handle that starts and ends edges, see `ConnectionMode::Loose`.
    let handles = [
        ("top", Position::Top),
        ("right", Position::Right),
        ("bottom", Position::Bottom),
        ("left", Position::Left),
    ]
    .map(|(id, position)| {
        let handle = props.handle(HandleType::Source, position).id(id);
        match (kind, position) {
            (Kind::Data, Position::Left) => handle.left(relative(SKEW / 2.0)),
            (Kind::Data, Position::Right) => handle.right(relative(SKEW / 2.0)),
            _ => handle,
        }
    });
    div()
        .relative()
        .size_full()
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| kind.paint(bounds, color, border, window),
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .size_full()
                .flex()
                .items_center()
                .px(relative(match kind {
                    Kind::Decision => 0.22,
                    Kind::Data => SKEW,
                    _ => 0.06,
                }))
                .text_size(props.px(12.0))
                .line_height(relative(1.3))
                .text_color(props.theme.node_text)
                .child(label),
        )
        .children(handles)
        .into_any_element()
}

// --- the text field in a shape, gpui has none ---

enum LabelEvent {
    Save,
    Cancel,
}

/// The label that is being edited. Offsets are bytes, except for the UTF-16 ones of the platform.
/// shortcut: the caret moves by `char`, use grapheme clusters for emoji sequences and the like.
struct LabelInput {
    focus: FocusHandle,
    text: String,
    /// Where the selection started and the caret, which are the same without a selection.
    anchor: usize,
    caret: usize,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    layout: TextLayout,
}

impl EventEmitter<LabelEvent> for LabelInput {}

impl LabelInput {
    fn new(text: String, cx: &mut Context<Self>) -> Self {
        Self {
            focus: cx.focus_handle(),
            anchor: 0,
            caret: text.len(),
            text,
            marked: None,
            layout: TextLayout::default(),
        }
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    fn move_to(&mut self, caret: usize, select: bool, cx: &mut Context<Self>) {
        self.caret = caret;
        if !select {
            self.anchor = caret;
        }
        cx.notify();
    }

    fn replace(&mut self, range: Range<usize>, text: &str, cx: &mut Context<Self>) {
        let text = text.replace(['\r', '\n'], " ");
        self.text.replace_range(range.clone(), &text);
        self.marked = None;
        self.move_to(range.start + text.len(), false, cx);
    }

    fn previous(&self) -> usize {
        let before = self.text[..self.caret].chars().next_back();
        self.caret - before.map_or(0, char::len_utf8)
    }

    fn next(&self) -> usize {
        let after = self.text[self.caret..].chars().next();
        self.caret + after.map_or(0, char::len_utf8)
    }

    fn range_to_utf16(&self, range: &Range<usize>) -> Range<usize> {
        let offset = |at: usize| self.text[..at].encode_utf16().count();
        offset(range.start)..offset(range.end)
    }

    fn range_from_utf16(&self, range: &Range<usize>) -> Range<usize> {
        from_utf16(&self.text, range.start)..from_utf16(&self.text, range.end)
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.marked.is_some() {
            return;
        }
        let modifiers = event.keystroke.modifiers;
        let selection = self.selection();
        let has_selection = !selection.is_empty();
        match event.keystroke.key.as_str() {
            "enter" => cx.emit(LabelEvent::Save),
            "escape" => cx.emit(LabelEvent::Cancel),
            "backspace" if has_selection => self.replace(selection, "", cx),
            "delete" if has_selection => self.replace(selection, "", cx),
            "backspace" => self.replace(self.previous()..self.caret, "", cx),
            "delete" => self.replace(self.caret..self.next(), "", cx),
            "left" if has_selection && !modifiers.shift => self.move_to(selection.start, false, cx),
            "right" if has_selection && !modifiers.shift => self.move_to(selection.end, false, cx),
            "left" => self.move_to(self.previous(), modifiers.shift, cx),
            "right" => self.move_to(self.next(), modifiers.shift, cx),
            "home" => self.move_to(0, modifiers.shift, cx),
            "end" => self.move_to(self.text.len(), modifiers.shift, cx),
            "a" if modifiers.secondary(cx) => {
                self.anchor = 0;
                self.move_to(self.text.len(), true, cx);
            }
            key @ ("c" | "x") if modifiers.secondary(cx) && has_selection => {
                let text = self.text[selection.clone()].to_string();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                if key == "x" {
                    self.replace(selection, "", cx);
                }
            }
            "v" if modifiers.secondary(cx) => {
                // the browser has no text here, it calls `EntityInputHandler::paste`
                let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) else {
                    return;
                };
                self.replace(selection, &text, cx);
            }
            // the platform sends the text to the `EntityInputHandler`
            _ => return,
        }
        cx.stop_propagation();
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let (Ok(caret) | Err(caret)) = self.layout.index_for_position(event.position);
        self.move_to(caret.min(self.text.len()), event.modifiers.shift, cx);
        // else the flow reports a double click on the node, which opens a new editor
        cx.stop_propagation();
    }

    /// Not a view of its own, because a node is laid out twice when it has to be measured.
    fn element(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let selected = HighlightStyle {
            background_color: Some(rgba(0x3367d955).into()),
            ..HighlightStyle::default()
        };
        let composing = HighlightStyle {
            underline: Some(UnderlineStyle {
                thickness: px(1.0),
                ..UnderlineStyle::default()
            }),
            ..HighlightStyle::default()
        };
        let highlight = match &self.marked {
            Some(marked) => (marked.clone(), composing),
            None => (self.selection(), selected),
        };
        let highlight = Some(highlight).filter(|(range, _)| !range.is_empty());
        let text = StyledText::new(self.text.clone()).with_highlights(highlight);
        self.layout = text.layout().clone();

        let (input, focus, layout) = (cx.entity(), self.focus.clone(), self.layout.clone());
        let caret = self.caret;
        div()
            .id("label")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            // the pointer sets the caret instead of dragging the node
            .occlude()
            .cursor_text()
            .size_full()
            .flex()
            .items_center()
            // `TextLayout` ignores `text_center` when it maps between caret and position
            .justify_center()
            .child(div().max_w_full().child(text))
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(&focus, ElementInputHandler::new(bounds, input), cx);
                        if let Some(at) = layout.position_for_index(caret) {
                            let caret = Bounds::new(at, size(px(1.5), layout.line_height()));
                            window.paint_quad(fill(caret, rgb(ACCENT)));
                        }
                    },
                )
                .absolute()
                .size_0(),
            )
            .into_any_element()
    }
}

/// The byte offset of a UTF-16 offset.
fn from_utf16(text: &str, offset: usize) -> usize {
    let mut units = 0;
    text.char_indices()
        .find(|(_, char)| {
            let found = units >= offset;
            units += char.len_utf16();
            found
        })
        .map_or(text.len(), |(at, _)| at)
}

impl EntityInputHandler for LabelInput {
    fn text_for_range(
        &mut self,
        range: Range<usize>,
        adjusted_range: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = self.range_from_utf16(&range);
        *adjusted_range = Some(self.range_to_utf16(&range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: self.range_to_utf16(&self.selection()),
            reversed: self.caret < self.anchor,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|range| self.range_to_utf16(range))
    }

    fn unmark_text(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        cx.notify();
    }

    fn replace_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range.map(|range| self.range_from_utf16(&range));
        let range = range.or(self.marked.clone()).unwrap_or(self.selection());
        self.replace(range, text, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range: Option<Range<usize>>,
        text: &str,
        selected: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.replace_text_in_range(range, text, window, cx);
        let start = self.caret - text.len();
        self.marked = (!text.is_empty()).then_some(start..self.caret);
        if let Some(selected) = selected {
            self.anchor = start + from_utf16(text, selected.start);
            self.caret = start + from_utf16(text, selected.end);
        }
    }

    fn bounds_for_range(
        &mut self,
        range: Range<usize>,
        _: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let start = self.range_from_utf16(&range).start;
        let at = self.layout.position_for_index(start)?;
        Some(Bounds::new(at, size(px(1.0), self.layout.line_height())))
    }

    fn character_index_for_point(
        &mut self,
        point: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.layout.index_for_position(point).ok()?;
        Some(self.range_to_utf16(&(0..index)).end)
    }
}

// --- the editor ---

struct Flowchart {
    flow: Entity<Flow>,
    /// The node whose label is being edited.
    editing: Option<(String, Entity<LabelInput>)>,
    added: usize,
}

fn edge(source: (&str, &str), target: (&str, &str), label: Option<&str>) -> Edge {
    Edge {
        source_handle: Some(source.1.into()),
        target_handle: Some(target.1.into()),
        label: label.map(Into::into),
        ..Edge::new(format!("{}-{}", source.0, target.0), source.0, target.0)
    }
}

/// The label for one more branch of a decision that already has `used`.
fn free_branch(used: &[&str]) -> Option<&'static str> {
    ["Yes", "No"]
        .into_iter()
        .find(|label| !used.contains(label))
}

/// Labels a new edge that leaves a decision.
fn label_branch(flow: &mut Flow, connection: &Connection, cx: &mut Context<Flow>) {
    let source = flow.node_lookup().get(&connection.source);
    if source.is_none_or(|node| node.data.kind != Kind::Decision) {
        return;
    }
    let branches = flow
        .edges()
        .iter()
        .filter(|edge| edge.source == connection.source);
    let used: Vec<_> = branches.filter_map(|edge| edge.label.as_deref()).collect();
    if let Some(label) = free_branch(&used) {
        set_label(flow, &get_edge_id(connection), Some(label), cx);
    }
}

fn set_label(flow: &mut Flow, id: &str, label: Option<&'static str>, cx: &mut Context<Flow>) {
    flow.update_edge(id, move |edge| edge.label = label.map(Into::into), cx);
}

impl Flowchart {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let this = cx.weak_entity();
        let editor = this.clone();
        let render = move |props: NodeProps<Shape>, _: &mut Window, cx: &mut App| {
            let input = editor.read_with(cx, |this, _| this.input_of(&props.id));
            render_shape(props, input.ok().flatten(), cx)
        };
        let props = FlowProps {
            default_nodes: Some(vec![
                shape("start", Kind::Terminal, "Start", 0.0, 0.0),
                shape("password", Kind::Data, "Enter password", 0.0, 100.0),
                shape("valid", Kind::Decision, "Is it correct?", 0.0, 200.0),
                shape("open", Kind::Process, "Open the dashboard", 0.0, 360.0),
                shape("end", Kind::Terminal, "End", 0.0, 460.0),
                shape("error", Kind::Process, "Show an error", 260.0, 225.0),
            ]),
            default_edges: Some(vec![
                edge(("start", "bottom"), ("password", "top"), None),
                edge(("password", "bottom"), ("valid", "top"), None),
                edge(("valid", "bottom"), ("open", "top"), Some("Yes")),
                edge(("valid", "right"), ("error", "left"), Some("No")),
                edge(("error", "top"), ("password", "right"), None),
                edge(("open", "bottom"), ("end", "top"), None),
            ]),
            node_types: [("shape".to_string(), Rc::new(render) as _)].into(),
            default_edge_options: Some(DefaultEdgeOptions {
                r#type: Some("smoothstep".into()),
                marker_end: Some(EdgeMarkerType::Marker(EdgeMarker {
                    width: Some(20.0),
                    height: Some(20.0),
                    ..EdgeMarker::new(MarkerType::ArrowClosed)
                })),
                ..DefaultEdgeOptions::default()
            }),
            connection_mode: ConnectionMode::Loose,
            connection_line_type: ConnectionLineType::SmoothStep,
            snap_to_grid: true,
            snap_grid: GRID,
            fit_view: true,
            layers: layers(this),
            ..FlowProps::default()
        };
        let flow = cx.new(|cx| Flow::new(props, cx));
        cx.subscribe_in(&flow, window, |this, flow, event, window, cx| match event {
            FlowEvent::NodeDoubleClick(node) => this.edit(node, window, cx),
            FlowEvent::Connect(connection) => {
                flow.update(cx, |flow, cx| label_branch(flow, connection, cx));
            }
            _ => {}
        })
        .detach();
        window.focus(&flow.focus_handle(cx), cx);
        Self {
            flow,
            editing: None,
            added: 0,
        }
    }

    fn input_of(&self, id: &str) -> Option<Entity<LabelInput>> {
        let (_, input) = self.editing.as_ref().filter(|(editing, _)| editing == id)?;
        Some(input.clone())
    }

    fn edit(&mut self, node: &Node<Shape>, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_edit(true, window, cx);
        let input = cx.new(|cx| LabelInput::new(node.data.label.to_string(), cx));
        let focus = input.read(cx).focus.clone();
        cx.subscribe_in(&input, window, |this, _, event, window, cx| {
            this.finish_edit(matches!(event, LabelEvent::Save), window, cx);
        })
        .detach();
        cx.on_blur(&focus, window, |this, window, cx| {
            this.finish_edit(true, window, cx);
        })
        .detach();
        window.focus(&focus, cx);
        self.editing = Some((node.id.clone(), input));
        cx.notify();
    }

    fn finish_edit(&mut self, save: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((id, input)) = self.editing.take() else {
            return;
        };
        let input = input.read(cx);
        let label = SharedString::from(input.text.clone());
        if input.focus.is_focused(window) {
            window.focus(&self.flow.focus_handle(cx), cx);
        }
        if save {
            self.flow.update(cx, |flow, cx| {
                flow.update_node_data(&id, move |shape| shape.label = label.clone(), cx);
            });
        }
        cx.notify();
    }

    /// Adds a shape in the center of the view.
    fn add(&mut self, kind: Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_edit(true, window, cx);
        self.added += 1;
        let id = format!("added-{}", self.added);
        self.flow.update(cx, |flow, cx| {
            let Viewport { x, y, zoom } = flow.viewport();
            let Dimensions { width, height } = flow.dimensions();
            let size = kind.size();
            let center = XYPosition {
                x: (width / 2.0 - x) / zoom - size.0 / 2.0,
                y: (height / 2.0 - y) / zoom - size.1 / 2.0,
            };
            let mut at = snap_position(center, GRID);
            while flow.nodes().iter().any(|node| node.position == at) {
                at.x += 2.0 * GRID[0];
                at.y += 2.0 * GRID[1];
            }
            flow.add_nodes(vec![shape(&id, kind, kind.name(), at.x, at.y)], cx);
            flow.unselect_all(cx);
            flow.add_selected_nodes(&[&id], cx);
        });
    }
}

impl Render for Flowchart {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().child(self.flow.clone())
    }
}

// --- palette and toolbars ---

fn button(id: impl Into<SharedString>) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded_md()
        .hover(|style| style.bg(rgb(0xeeeeee)))
        .cursor_pointer()
}

/// An icon from <https://lucide.dev>, see `../icons/LICENSE`.
fn icon(data: &'static [u8]) -> impl IntoElement {
    svg().data(data).size(px(16.0)).text_color(rgb(0x222222))
}

fn delete_button() -> gpui::Stateful<gpui::Div> {
    button("delete")
        .child(icon(include_bytes!("../icons/trash-2.svg")))
        .child("Delete")
}

/// The look of the palette and the toolbars.
fn bar<Element: Styled>(element: Element) -> Element {
    element
        .flex()
        .gap_1()
        .p_1()
        .bg(gpui::white())
        .border_1()
        .border_color(rgb(0xdddddd))
        .rounded_lg()
        .shadow_md()
        .text_size(px(12.0))
        .text_color(rgb(0x222222))
}

fn palette(this: &WeakEntity<Flowchart>) -> impl IntoElement + use<> {
    bar(Panel::new(PanelPosition::TopLeft))
        .flex_col()
        .children(Kind::ALL.map(|kind| {
            let this = this.clone();
            button(kind.name())
                .child(icon(kind.icon()))
                .child(kind.name())
                .on_click(move |_, window, cx| {
                    this.update(cx, |this, cx| this.add(kind, window, cx)).ok();
                })
        }))
}

/// Changes the shape of a node or deletes it.
fn node_toolbar(flow: &Entity<Flow>, id: &str) -> impl IntoElement + use<> {
    let shapes = Kind::ALL.map(|kind| {
        let (flow, id) = (flow.clone(), id.to_string());
        button(kind.name())
            .child(icon(kind.icon()))
            .on_click(move |_, _, cx| {
                flow.update(cx, |flow, cx| {
                    flow.update_node_data(&id, move |shape| shape.kind = kind, cx);
                });
            })
    });
    let (target, target_id) = (flow.clone(), id.to_string());
    bar(NodeToolbar::new(flow, [id]))
        .children(shapes)
        .child(delete_button().on_click(move |_, _, cx| {
            target.update(cx, |flow, cx| flow.delete_elements(&[&target_id], &[], cx));
        }))
}

/// Controls at the corners. The lines of a `NodeResizer` would cover the handles of the shape.
fn resizer(flow: &Entity<Flow>, id: &str) -> impl IntoElement + use<> {
    div().children(XY_RESIZER_HANDLE_POSITIONS.map(|position| {
        NodeResizeControl {
            position,
            boundaries: ResizeBoundaries {
                min_width: 60.0,
                min_height: 30.0,
                ..ResizeBoundaries::default()
            },
            ..NodeResizeControl::new(flow, id)
        }
        .size(px(8.0))
    }))
}

/// Labels the selected edge or deletes it.
fn edge_toolbar(flow: &Entity<Flow>, id: &str) -> impl IntoElement + use<> {
    let labels = [("Yes", Some("Yes")), ("No", Some("No")), ("No label", None)];
    let labels = labels.map(|(name, label)| {
        let (flow, id) = (flow.clone(), id.to_string());
        button(name).child(name).on_click(move |_, _, cx| {
            flow.update(cx, |flow, cx| set_label(flow, &id, label, cx));
        })
    });
    let (target, target_id) = (flow.clone(), id.to_string());
    let toolbar = EdgeToolbar {
        // above the label
        align_y: AlignY::Bottom,
        ..EdgeToolbar::new(flow, id)
    };
    bar(toolbar)
        .mb(px(20.0))
        .children(labels)
        .child(delete_button().on_click(move |_, _, cx| {
            target.update(cx, |flow, cx| flow.delete_elements(&[], &[&target_id], cx));
        }))
}

/// Everything for the only selected node or edge.
fn selection_tools(this: &WeakEntity<Flowchart>, flow: &Entity<Flow>, cx: &App) -> gpui::Div {
    let is_editing = this
        .read_with(cx, |this, _| this.editing.is_some())
        .unwrap_or(false);
    let state = flow.read(cx);
    let nodes = state
        .nodes()
        .iter()
        .filter(|node| node.selected == Some(true));
    let edges = state
        .edges()
        .iter()
        .filter(|edge| edge.selected == Some(true));
    let nodes: Vec<_> = nodes.map(|node| node.id.as_str()).collect();
    let edges: Vec<_> = edges.map(|edge| edge.id.as_str()).collect();
    match (&nodes[..], &edges[..]) {
        ([id], []) if !is_editing => div().child(resizer(flow, id)).child(node_toolbar(flow, id)),
        ([], [id]) => div().child(edge_toolbar(flow, id)),
        _ => div(),
    }
}

fn layers(this: WeakEntity<Flowchart>) -> Vec<(LayerPosition, LayerRenderer<Shape, ()>)> {
    let editor = this.clone();
    vec![
        (
            LayerPosition::Background,
            Rc::new(|flow, _, cx| Background::new(flow, cx).into_any_element()),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(move |flow, _, cx| selection_tools(&editor, flow, cx).into_any_element()),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(|flow, _, _| Controls::new(flow).into_any_element()),
        ),
        (
            LayerPosition::Foreground,
            Rc::new(move |_, _, _| palette(&this).into_any_element()),
        ),
    ]
}

/// Also called by the web demo, see `crates/gpui-flow-demo`.
pub fn open(cx: &mut App) {
    cx.open_window(WindowOptions::default(), |window, cx| {
        cx.new(|cx| Flowchart::new(window, cx))
    })
    .detach_and_log_err(cx);
    cx.activate(true);
}

fn main() {
    gpui_platform::application().run(open);
}

#[cfg(test)]
mod tests {
    use gpui::{Modifiers, TestAppContext, VisualTestContext};

    use super::*;

    fn center_of(chart: &Entity<Flowchart>, id: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
        chart.read_with(cx, |chart, cx| {
            let flow = chart.flow.read(cx);
            let node = &flow.node_lookup()[id];
            let XYPosition { x, y } = node.internals.position_absolute;
            let (width, height) = node.data.kind.size();
            flow.flow_to_screen_position(XYPosition {
                x: x + width / 2.0,
                y: y + height / 2.0,
            })
        })
    }

    fn double_click(at: Point<Pixels>, cx: &mut VisualTestContext) {
        cx.simulate_click(at, Modifiers::default());
        cx.simulate_event(MouseDownEvent {
            position: at,
            button: MouseButton::Left,
            click_count: 2,
            ..MouseDownEvent::default()
        });
        cx.simulate_event(gpui::MouseUpEvent {
            position: at,
            button: MouseButton::Left,
            click_count: 2,
            ..gpui::MouseUpEvent::default()
        });
    }

    fn label(chart: &Entity<Flowchart>, id: &str, cx: &mut VisualTestContext) -> String {
        chart.read_with(cx, |chart, cx| {
            chart.flow.read(cx).node_lookup()[id].data.label.to_string()
        })
    }

    #[gpui::test]
    fn double_click_edits_a_label(cx: &mut TestAppContext) {
        let (chart, cx) = cx.add_window_view(Flowchart::new);
        // an inactive window has no blur events
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let at = center_of(&chart, "error", cx);

        double_click(at, cx);
        cx.simulate_input("Sai mật khẩu 😀!");
        // left of the `!`, the emoji has two UTF-16 units and four bytes
        cx.simulate_keystrokes("left backspace backspace end backspace enter");
        assert_eq!(label(&chart, "error", cx), "Sai mật khẩu");

        // the keys are for the flow again
        assert!(chart.read_with(cx, |chart, _| chart.editing.is_none()));
        cx.simulate_keystrokes("backspace");
        assert!(chart.read_with(cx, |chart, cx| {
            chart.flow.read(cx).node_lookup().get("error").is_none()
        }));

        let at = center_of(&chart, "open", cx);
        double_click(at, cx);
        cx.simulate_input("x");
        cx.simulate_keystrokes("escape");
        assert_eq!(label(&chart, "open", cx), "Open the dashboard");

        // a click somewhere else saves
        double_click(at, cx);
        cx.simulate_input("x");
        let elsewhere = center_of(&chart, "end", cx);
        cx.simulate_click(elsewhere, Modifiers::default());
        assert_eq!(label(&chart, "open", cx), "x");
    }

    #[gpui::test]
    fn a_double_click_in_the_editor_keeps_the_typed_text(cx: &mut TestAppContext) {
        let (chart, cx) = cx.add_window_view(Flowchart::new);
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        let at = center_of(&chart, "error", cx);

        double_click(at, cx);
        cx.simulate_input("typed");
        double_click(at, cx);
        // the input still has the focus
        cx.simulate_keystrokes("end");
        cx.simulate_input("!");
        cx.simulate_keystrokes("enter");
        assert_eq!(label(&chart, "error", cx), "typed!");
    }

    #[gpui::test]
    fn an_input_method_composes_in_place(cx: &mut TestAppContext) {
        let window = cx.add_window(|_, _| gpui::Empty);
        let input = cx.new(|cx| LabelInput::new("a 😀 b".into(), cx));
        window
            .update(cx, |_, window, cx| {
                input.update(cx, |input, cx| {
                    // selects the emoji, in UTF-16
                    input.replace_and_mark_text_in_range(Some(2..4), "vie", None, window, cx);
                    assert_eq!(input.marked_text_range(window, cx), Some(2..5));
                    input.replace_and_mark_text_in_range(None, "việ", Some(1..1), window, cx);
                    assert_eq!((input.text.as_str(), input.caret), ("a việ b", 3));
                    input.replace_text_in_range(None, "việt", window, cx);
                    assert_eq!(input.text, "a việt b");
                    assert_eq!((input.marked.clone(), input.caret), (None, "a việt".len()));
                });
            })
            .unwrap();
    }

    #[test]
    fn a_decision_gets_yes_then_no() {
        assert_eq!(free_branch(&[]), Some("Yes"));
        assert_eq!(free_branch(&["Yes"]), Some("No"));
        assert_eq!(free_branch(&["No"]), Some("Yes"));
        assert_eq!(free_branch(&["No", "Yes"]), None);
    }
}
