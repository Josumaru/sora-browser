#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

use sora_dom::{Document, Handle, StyledDocument};
use sora_layout::LayoutTree;

/// An sRGB color with straight (non-premultiplied) alpha, components in `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red.
    pub r: f32,
    /// Green.
    pub g: f32,
    /// Blue.
    pub b: f32,
    /// Alpha.
    pub a: f32,
}

impl Color {
    fn from_css(value: &str) -> Option<Self> {
        let value = value.trim().to_ascii_lowercase();
        if let Some(color) = parse_hex(&value) {
            return Some(color);
        }

        let (red, green, blue, alpha): (f32, f32, f32, f32) = match value.as_str() {
            "transparent" => (0.0, 0.0, 0.0, 0.0),
            "black" => (0.0, 0.0, 0.0, 1.0),
            "white" => (1.0, 1.0, 1.0, 1.0),
            "red" => (1.0, 0.0, 0.0, 1.0),
            "green" => (0.0, 128.0 / 255.0, 0.0, 1.0),
            "blue" => (0.0, 0.0, 1.0, 1.0),
            "gray" | "grey" => (128.0 / 255.0, 128.0 / 255.0, 128.0 / 255.0, 1.0),
            "yellow" => (1.0, 1.0, 0.0, 1.0),
            "orange" => (1.0, 165.0 / 255.0, 0.0, 1.0),
            "purple" => (128.0 / 255.0, 0.0, 128.0 / 255.0, 1.0),
            _ => return None,
        };

        Some(Self {
            r: red,
            g: green,
            b: blue,
            a: alpha,
        })
    }
}

fn parse_hex(value: &str) -> Option<Color> {
    let hex = value.strip_prefix('#')?;
    let (red, green, blue) = match hex.len() {
        3 => {
            let red = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let green = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let blue = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (red, green, blue)
        }
        6 => {
            let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (red, green, blue)
        }
        _ => return None,
    };

    Some(Color {
        r: f32::from(red) / 255.0,
        g: f32::from(green) / 255.0,
        b: f32::from(blue) / 255.0,
        a: 1.0,
    })
}

/// A single draw instruction.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A filled axis-aligned rectangle.
    Rect {
        /// Left offset in pixels.
        x: f32,
        /// Top offset in pixels.
        y: f32,
        /// Width in pixels.
        width: f32,
        /// Height in pixels.
        height: f32,
        /// Fill color.
        color: Color,
    },
}

/// A back-to-front list of draw items.
#[derive(Debug, Default, Clone)]
pub struct Scene {
    items: Vec<Item>,
}

impl Scene {
    /// The draw items, in painting order (earlier is below later).
    #[must_use]
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    /// Appends an item on top of the scene.
    pub fn push(&mut self, item: Item) {
        self.items.push(item);
    }

    /// The number of items.
    #[must_use]
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether the scene has no items.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// Builds a [`Scene`] from a document and its computed layout.
#[must_use]
pub fn build_scene(document: &Document, layout: &LayoutTree) -> Scene {
    let styles = document.compute_styles();
    let mut scene = Scene::default();
    paint_node(document.root(), &styles, layout, &mut scene);
    scene
}

/// Like [`build_scene`], but first paints an opaque white canvas covering the
/// viewport (the browser's default page background).
#[must_use]
pub fn build_scene_with_canvas(document: &Document, layout: &LayoutTree) -> Scene {
    let mut scene = Scene::default();
    let (width, height) = layout.root_size();
    if width > 0.0 && height > 0.0 {
        scene.push(Item::Rect {
            x: 0.0,
            y: 0.0,
            width,
            height,
            color: Color {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            },
        });
    }
    let styles = document.compute_styles();
    paint_node(document.root(), &styles, layout, &mut scene);
    scene
}

fn paint_node(node: &Handle, styles: &StyledDocument, layout: &LayoutTree, scene: &mut Scene) {
    if node.is_element() {
        paint_background(node, styles, layout, scene);
    }
    for child in node.children.borrow().iter() {
        paint_node(child, styles, layout, scene);
    }
}

fn paint_background(
    node: &Handle,
    styles: &StyledDocument,
    layout: &LayoutTree,
    scene: &mut Scene,
) {
    let Some(style) = styles.style_of(node) else {
        return;
    };
    let Some(color) = style.get("background-color").and_then(Color::from_css) else {
        return;
    };
    if color.a <= 0.0 {
        return;
    }
    let Some(rect) = layout.rect_of(node) else {
        return;
    };
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }

    scene.push(Item::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.width,
        height: rect.height,
        color,
    });
}

#[cfg(test)]
mod tests {
    use sora_dom::Document;
    use sora_layout::{LayoutTree, Viewport};

    use super::{Color, Item, build_scene};

    fn scene_for(html: &str) -> (Document, LayoutTree, super::Scene) {
        let document = sora_dom::parse(html);
        let layout = LayoutTree::new(
            &document,
            Viewport {
                width: 800.0,
                height: 600.0,
            },
        )
        .unwrap();
        let scene = build_scene(&document, &layout);
        (document, layout, scene)
    }

    #[test]
    fn paints_background_rectangle() {
        let (_doc, _layout, scene) = scene_for(
            r#"<div style="width: 100px; height: 50px; background-color: #ff0000"></div>"#,
        );

        assert_eq!(scene.len(), 1);
        match &scene.items()[0] {
            Item::Rect {
                width,
                height,
                color,
                ..
            } => {
                assert_eq!((*width, *height), (100.0, 50.0));
                assert_eq!(
                    *color,
                    Color {
                        r: 1.0,
                        g: 0.0,
                        b: 0.0,
                        a: 1.0
                    }
                );
            }
        }
    }

    #[test]
    fn skips_elements_without_background() {
        let (_doc, _layout, scene) = scene_for("<div style=\"width: 10px; height: 10px\"></div>");
        assert!(scene.is_empty());
    }

    #[test]
    fn nested_backgrounds_paint_parent_before_child() {
        let (_doc, _layout, scene) = scene_for(
            r#"<div style="width: 100px; height: 100px; background-color: blue">\
                 <div style="width: 50px; height: 50px; background-color: orange"></div>\
               </div>"#,
        );
        assert_eq!(scene.len(), 2);
        let parent = match &scene.items()[0] {
            Item::Rect { color, .. } => *color,
        };
        let child = match &scene.items()[1] {
            Item::Rect { color, .. } => *color,
        };
        assert_eq!((parent.b, child.r), (1.0, 1.0));
    }
}
