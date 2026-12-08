#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::rc::Rc;

use parley::style::StyleProperty;
use parley::{FontContext, LayoutContext};
use sora_common::error::{Error, Result};
use sora_dom::{ComputedStyle, Document, Handle, StyledDocument};
use taffy::{
    AvailableSpace, Dimension, Display, LengthPercentage, LengthPercentageAuto, NodeId,
    Rect as TaffyRect, Size as TaffySize, Style, TaffyTree,
};

/// The available viewport for a layout pass, in CSS pixels.
#[derive(Debug, Clone, Copy)]
pub struct Viewport {
    /// Width in pixels.
    pub width: f32,
    /// Height in pixels.
    pub height: f32,
}

/// A laid-out rectangle, relative to the document origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Left offset in pixels.
    pub x: f32,
    /// Top offset in pixels.
    pub y: f32,
    /// Width in pixels.
    pub width: f32,
    /// Height in pixels.
    pub height: f32,
}

/// Shared text shaping state for a single layout pass.
struct TextEngine {
    font_cx: FontContext,
    layout_cx: LayoutContext<[u8; 4]>,
}

impl TextEngine {
    fn new() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
        }
    }

    /// Measures a text run, wrapping at `max_width`.
    fn measure(&mut self, text: &str, font_size: f32, max_width: f32) -> (f32, f32) {
        let mut builder = self
            .layout_cx
            .ranged_builder(&mut self.font_cx, text, 1.0, true);
        builder.push_default(StyleProperty::FontSize(font_size));
        let mut layout = builder.build(text);
        let max_advance = if max_width.is_finite() {
            Some(max_width)
        } else {
            None
        };
        layout.break_all_lines(max_advance);
        (layout.width(), layout.height())
    }
}

/// The result of laying out a document: a taffy tree plus node geometry.
pub struct LayoutTree {
    tree: TaffyTree<()>,
    root: NodeId,
    rects: HashMap<usize, Rect>,
}

impl LayoutTree {
    /// Lays out `document` within `viewport`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Layout`] if taffy rejects a node or the layout pass.
    pub fn new(document: &Document, viewport: Viewport) -> Result<Self> {
        let styled = document.compute_styles();
        let mut tree: TaffyTree<()> = TaffyTree::new();
        let mut ids = HashMap::new();
        let mut text = TextEngine::new();

        let root = build(
            &mut tree,
            &styled,
            &mut text,
            document.root(),
            viewport,
            true,
            16.0,
            viewport.width,
            &mut ids,
        )?;

        tree.compute_layout(
            root,
            TaffySize {
                width: AvailableSpace::Definite(viewport.width),
                height: AvailableSpace::Definite(viewport.height),
            },
        )
        .map_err(|err| Error::Layout(err.to_string()))?;

        let mut rects = HashMap::new();
        collect_rects(document.root(), (0.0, 0.0), &tree, &ids, &mut rects);

        Ok(Self { tree, root, rects })
    }

    /// The absolute (document-relative) rectangle of `node`, if laid out.
    #[must_use]
    pub fn rect_of(&self, node: &Handle) -> Option<Rect> {
        self.rects.get(&(Rc::as_ptr(node) as usize)).copied()
    }

    /// The size of the laid-out root, in pixels.
    #[must_use]
    pub fn root_size(&self) -> (f32, f32) {
        self.tree
            .layout(self.root)
            .map_or((0.0, 0.0), |layout| (layout.size.width, layout.size.height))
    }
}

/// Walks the DOM accumulating taffy's parent-relative locations into absolute
/// document coordinates.
fn collect_rects(
    node: &Handle,
    origin: (f32, f32),
    tree: &TaffyTree<()>,
    ids: &HashMap<usize, NodeId>,
    rects: &mut HashMap<usize, Rect>,
) {
    let Some(id) = ids.get(&(Rc::as_ptr(node) as usize)).copied() else {
        return;
    };
    let Ok(layout) = tree.layout(id) else {
        return;
    };

    let x = origin.0 + layout.location.x;
    let y = origin.1 + layout.location.y;
    rects.insert(
        Rc::as_ptr(node) as usize,
        Rect {
            x,
            y,
            width: layout.size.width,
            height: layout.size.height,
        },
    );

    for child in node.children.borrow().iter() {
        collect_rects(child, (x, y), tree, ids, rects);
    }
}

#[allow(clippy::too_many_arguments)]
fn build(
    tree: &mut TaffyTree<()>,
    styled: &StyledDocument,
    text: &mut TextEngine,
    node: &Handle,
    viewport: Viewport,
    is_root: bool,
    inherited_font_size: f32,
    available_width: f32,
    ids: &mut HashMap<usize, NodeId>,
) -> Result<NodeId> {
    let computed = styled.style_of(node);
    let font_size = computed
        .and_then(|style| style.length("font-size"))
        .unwrap_or(inherited_font_size);
    let available = computed
        .and_then(|style| style.length("width"))
        .unwrap_or(available_width);

    let mut style = element_style(computed);
    if is_root {
        style.size = TaffySize {
            width: Dimension::length(viewport.width),
            height: Dimension::length(viewport.height),
        };
    }

    let mut children = Vec::new();
    for child in node.children() {
        if child.is_element() {
            children.push(build(
                tree, styled, text, &child, viewport, false, font_size, available, ids,
            )?);
        } else if let Some(content) = child.text() {
            if content.trim().is_empty() {
                continue;
            }
            let (width, height) = text.measure(&content, font_size, available);
            let id = tree
                .new_leaf(Style {
                    display: Display::Block,
                    size: TaffySize {
                        width: Dimension::length(width),
                        height: Dimension::length(height),
                    },
                    ..Default::default()
                })
                .map_err(|err| Error::Layout(err.to_string()))?;
            ids.insert(Rc::as_ptr(&child) as usize, id);
            children.push(id);
        }
    }

    let id = if children.is_empty() {
        tree.new_leaf(style)
    } else {
        tree.new_with_children(style, &children)
    }
    .map_err(|err| Error::Layout(err.to_string()))?;

    ids.insert(Rc::as_ptr(node) as usize, id);
    Ok(id)
}

fn element_style(computed: Option<&ComputedStyle>) -> Style {
    let mut style = Style {
        display: Display::Block,
        ..Default::default()
    };

    let Some(computed) = computed else {
        return style;
    };

    match computed.get("display") {
        Some("flex") => style.display = Display::Flex,
        Some("none") => style.display = Display::None,
        _ => {}
    }

    if let Some(width) = computed.length("width") {
        style.size.width = Dimension::length(width);
    }
    if let Some(height) = computed.length("height") {
        style.size.height = Dimension::length(height);
    }

    apply_margin(computed, &mut style);
    apply_padding(computed, &mut style);
    style
}

fn apply_margin(computed: &ComputedStyle, style: &mut Style) {
    if let Some(value) = computed.length("margin") {
        style.margin = TaffyRect {
            left: LengthPercentageAuto::length(value),
            right: LengthPercentageAuto::length(value),
            top: LengthPercentageAuto::length(value),
            bottom: LengthPercentageAuto::length(value),
        };
    }
    for (property, side) in [
        ("margin-top", &mut style.margin.top),
        ("margin-right", &mut style.margin.right),
        ("margin-bottom", &mut style.margin.bottom),
        ("margin-left", &mut style.margin.left),
    ] {
        if let Some(value) = computed.length(property) {
            *side = LengthPercentageAuto::length(value);
        }
    }
}

fn apply_padding(computed: &ComputedStyle, style: &mut Style) {
    if let Some(value) = computed.length("padding") {
        style.padding = TaffyRect {
            left: LengthPercentage::length(value),
            right: LengthPercentage::length(value),
            top: LengthPercentage::length(value),
            bottom: LengthPercentage::length(value),
        };
    }
    for (property, side) in [
        ("padding-top", &mut style.padding.top),
        ("padding-right", &mut style.padding.right),
        ("padding-bottom", &mut style.padding.bottom),
        ("padding-left", &mut style.padding.left),
    ] {
        if let Some(value) = computed.length(property) {
            *side = LengthPercentage::length(value);
        }
    }
}

#[cfg(test)]
mod tests {
    use sora_dom::{Document, Handle, parse};

    use super::{LayoutTree, Rect, Viewport};

    fn find_by_id(node: &Handle, id: &str) -> Option<Handle> {
        if node.attribute("id").as_deref() == Some(id) {
            return Some(node.clone());
        }
        for child in node.children.borrow().iter() {
            if let Some(found) = find_by_id(child, id) {
                return Some(found);
            }
        }
        None
    }

    fn layout(html: &str) -> (Document, LayoutTree) {
        let doc = parse(html);
        let tree = LayoutTree::new(
            &doc,
            Viewport {
                width: 800.0,
                height: 600.0,
            },
        )
        .unwrap();
        (doc, tree)
    }

    fn rect(doc: &Document, tree: &LayoutTree, id: &str) -> Rect {
        let node = find_by_id(doc.root(), id).expect("element present");
        tree.rect_of(&node).expect("laid out")
    }

    #[test]
    fn blocks_stack_vertically_with_margins() {
        let (doc, tree) = layout(
            r#"<div id="a" style="width: 100px; height: 50px"></div><div id="b" style="width: 50px; height: 20px; margin-top: 10px"></div>"#,
        );
        let a = rect(&doc, &tree, "a");
        let b = rect(&doc, &tree, "b");
        assert_eq!((a.x, a.y, a.width, a.height), (0.0, 0.0, 100.0, 50.0));
        assert_eq!(b.y, 60.0, "b should sit below a plus its top margin");
        assert_eq!((b.x, b.width, b.height), (0.0, 50.0, 20.0));
    }

    #[test]
    fn flex_row_places_children_side_by_side() {
        let (doc, tree) = layout(
            r#"<div id="row" style="display: flex; width: 300px; height: 100px"><div id="c1" style="width: 100px; height: 100px"></div><div id="c2" style="width: 50px; height: 100px"></div></div>"#,
        );
        let row = rect(&doc, &tree, "row");
        let c1 = rect(&doc, &tree, "c1");
        let c2 = rect(&doc, &tree, "c2");
        assert_eq!((row.width, row.height), (300.0, 100.0));
        assert_eq!((c1.x, c1.width), (0.0, 100.0));
        assert_eq!((c2.x, c2.width), (100.0, 50.0));
    }

    #[test]
    fn display_none_is_not_laid_out() {
        let (doc, tree) = layout(r#"<div id="gone" style="display: none; width: 10px"></div>"#);
        let gone = rect(&doc, &tree, "gone");
        assert_eq!((gone.width, gone.height), (0.0, 0.0));
    }

    #[test]
    fn text_contributes_height() {
        let (doc, tree) = layout(
            r#"<p id="p" style="width: 120px; font-size: 16px">hello world this is a reasonably long sentence that should wrap onto several lines</p>"#,
        );
        let paragraph = rect(&doc, &tree, "p");
        assert!(
            paragraph.height > 0.0,
            "paragraph height should be driven by its text, was {}",
            paragraph.height
        );
    }
}
