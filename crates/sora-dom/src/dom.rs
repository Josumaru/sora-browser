//! DOM nodes, the document, and the tree-construction helpers shared with the
//! HTML `TreeSink` in [`crate::html`].

use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::fmt::{self, Write as _};
use std::rc::{Rc, Weak};

use html5ever::tendril::StrTendril;
use html5ever::tree_builder::QuirksMode;
use html5ever::{Attribute, QualName};

use crate::css::{Stylesheet, compute_style};

/// A reference to a DOM node.
pub type Handle = Rc<Node>;

/// A weak reference to a DOM node (used for parent pointers).
pub type WeakHandle = Weak<Node>;

/// The different kinds of DOM nodes.
#[derive(Debug, Clone)]
pub enum NodeData {
    /// The document root.
    Document,
    /// A `<!DOCTYPE ...>` declaration.
    Doctype {
        /// The doctype name.
        name: StrTendril,
        /// The public identifier, if any.
        public_id: StrTendril,
        /// The system identifier, if any.
        system_id: StrTendril,
    },
    /// A text node.
    Text {
        /// The text contents.
        contents: RefCell<StrTendril>,
    },
    /// A comment.
    Comment {
        /// The comment contents.
        contents: StrTendril,
    },
    /// An element with attributes.
    Element {
        /// The element's qualified name.
        name: QualName,
        /// The element's attributes.
        attrs: RefCell<Vec<Attribute>>,
        /// For `<template>` elements, the template contents fragment.
        template_contents: RefCell<Option<Handle>>,
        /// Whether this is an HTML integration point (`MathML` `annotation-xml`).
        mathml_annotation_xml_integration_point: bool,
    },
    /// A processing instruction.
    ProcessingInstruction {
        /// The PI target.
        target: StrTendril,
        /// The PI data.
        contents: StrTendril,
    },
}

/// A DOM node.
pub struct Node {
    /// The parent node, as a weak reference.
    pub parent: Cell<Option<WeakHandle>>,
    /// The child nodes.
    pub children: RefCell<Vec<Handle>>,
    /// The node's data.
    pub data: NodeData,
}

#[allow(clippy::missing_fields_in_debug)]
impl fmt::Debug for Node {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Node")
            .field("data", &self.data)
            .field("children", &self.children)
            .finish()
    }
}

impl Node {
    /// Creates a new node from `data`.
    #[must_use]
    pub(crate) fn new(data: NodeData) -> Handle {
        Rc::new(Self {
            parent: Cell::new(None),
            children: RefCell::new(Vec::new()),
            data,
        })
    }

    /// Whether this node is an element.
    #[must_use]
    pub fn is_element(&self) -> bool {
        matches!(&self.data, NodeData::Element { .. })
    }

    /// The qualified name of this node, if it is an element.
    #[must_use]
    pub fn element_name(&self) -> Option<&QualName> {
        match &self.data {
            NodeData::Element { name, .. } => Some(name),
            _ => None,
        }
    }

    /// The lowercased local name of this node, if it is an element.
    #[must_use]
    pub fn local_name(&self) -> Option<String> {
        self.element_name().map(|name| name.local.to_string())
    }

    /// The value of attribute `name` on this element, if present.
    #[must_use]
    pub fn attribute(&self, name: &str) -> Option<String> {
        let NodeData::Element { attrs, .. } = &self.data else {
            return None;
        };
        attrs
            .borrow()
            .iter()
            .find(|attr| &*attr.name.local == name)
            .map(|attr| attr.value.to_string())
    }

    /// The text content of this node, if it is a text node.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        match &self.data {
            NodeData::Text { contents } => Some(contents.borrow().to_string()),
            _ => None,
        }
    }

    /// The concatenated text of all descendant text nodes (like `Node.textContent`).
    #[must_use]
    pub fn text_content(&self) -> String {
        let mut out = String::new();
        collect_text(self, &mut out);
        out
    }

    /// A snapshot of this node's children.
    #[must_use]
    pub fn children(&self) -> Vec<Handle> {
        self.children.borrow().clone()
    }
}

fn collect_text(node: &Node, out: &mut String) {
    if let NodeData::Text { contents } = &node.data {
        out.push_str(&contents.borrow().to_string());
    }
    for child in node.children.borrow().iter() {
        collect_text(child, out);
    }
}

/// The parsed document: the root node plus parser diagnostics.
pub struct Document {
    pub(crate) root_node: Handle,
    pub(crate) errors: RefCell<Vec<Cow<'static, str>>>,
    pub(crate) quirks_mode: Cell<QuirksMode>,
}

impl Document {
    /// Creates an empty document (a lone root node).
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            root_node: Node::new(NodeData::Document),
            errors: RefCell::new(Vec::new()),
            quirks_mode: Cell::new(QuirksMode::NoQuirks),
        }
    }

    /// The document root node.
    #[must_use]
    pub fn root(&self) -> &Handle {
        &self.root_node
    }

    /// The document's quirks mode.
    #[must_use]
    pub fn quirks_mode(&self) -> QuirksMode {
        self.quirks_mode.get()
    }

    /// The number of parse errors recorded.
    #[must_use]
    pub fn error_count(&self) -> usize {
        self.errors.borrow().len()
    }

    /// The parse errors recorded, as strings.
    #[must_use]
    pub fn errors(&self) -> Vec<String> {
        self.errors
            .borrow()
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// Renders the tree as an indented, human-readable string (for debugging and
    /// golden tests).
    #[must_use]
    pub fn dump(&self) -> String {
        let mut out = String::new();
        dump_node(&self.root_node, 0, &mut out);
        out
    }

    /// Renders the tree like [`Document::dump`], annotating each element with its
    /// cascaded style from `<style>` elements embedded in the document.
    #[must_use]
    pub fn styled_dump(&self) -> String {
        let mut css = String::new();
        collect_style_text(&self.root_node, &mut css);
        self.styled_dump_with(&css)
    }

    /// Like [`Document::styled_dump`] but also applies the given `css`, as if it
    /// were an additional (later) stylesheet.
    #[must_use]
    pub fn styled_dump_with(&self, css: &str) -> String {
        let sheets = [Stylesheet::parse(css)];
        let mut out = String::new();
        let mut ancestors = Vec::new();
        dump_styled(&self.root_node, 0, &mut ancestors, &sheets, &mut out);
        out
    }
}

fn dump_node(node: &Handle, depth: usize, out: &mut String) {
    let indent = "  ".repeat(depth);
    match &node.data {
        NodeData::Document => {
            for child in node.children.borrow().iter() {
                dump_node(child, depth, out);
            }
        }
        NodeData::Doctype { name, .. } => {
            let _ = writeln!(out, "{indent}<!DOCTYPE {name}>");
        }
        NodeData::Text { contents } => {
            let text = contents.borrow().to_string();
            let text = text.trim();
            if !text.is_empty() {
                let _ = writeln!(out, "{indent}\"{text}\"");
            }
        }
        NodeData::Comment { contents } => {
            let _ = writeln!(out, "{indent}<!--{contents}-->");
        }
        NodeData::Element { name, attrs, .. } => {
            let mut line = format!("{indent}<{}", name.local);
            for attr in attrs.borrow().iter() {
                let _ = write!(line, " {}=\"{}\"", attr.name.local, &*attr.value);
            }
            line.push('>');
            let _ = writeln!(out, "{line}");
            for child in node.children.borrow().iter() {
                dump_node(child, depth + 1, out);
            }
        }
        NodeData::ProcessingInstruction { target, .. } => {
            let _ = writeln!(out, "{indent}<?{target}?>");
        }
    }
}

/// Appends the text of every `<style>` element under `node` to `out`.
fn collect_style_text(node: &Handle, out: &mut String) {
    if node.local_name().as_deref() == Some("style") {
        out.push_str(&node.text_content());
        return;
    }
    for child in node.children.borrow().iter() {
        collect_style_text(child, out);
    }
}

/// Like [`dump_node`] but appends each element's computed style in braces.
fn dump_styled(
    node: &Handle,
    depth: usize,
    ancestors: &mut Vec<Handle>,
    sheets: &[Stylesheet],
    out: &mut String,
) {
    let indent = "  ".repeat(depth);
    match &node.data {
        NodeData::Document => {
            for child in node.children.borrow().iter() {
                dump_styled(child, depth, ancestors, sheets, out);
            }
        }
        NodeData::Text { contents } => {
            let text = contents.borrow().to_string();
            let text = text.trim();
            if !text.is_empty() {
                let _ = writeln!(out, "{indent}\"{text}\"");
            }
        }
        NodeData::Element { name, attrs, .. } => {
            let style = compute_style(node, ancestors, sheets);
            let mut line = format!("{indent}<{}", name.local);
            for attr in attrs.borrow().iter() {
                let _ = write!(line, " {}=\"{}\"", attr.name.local, &*attr.value);
            }
            line.push('>');
            if !style.is_empty() {
                line.push_str(" {");
                for (property, value) in &style {
                    let _ = write!(line, " {property}: {value};");
                }
                line.push_str(" }");
            }
            let _ = writeln!(out, "{line}");

            ancestors.push(node.clone());
            for child in node.children.borrow().iter() {
                dump_styled(child, depth + 1, ancestors, sheets, out);
            }
            ancestors.pop();
        }
        NodeData::Doctype { name, .. } => {
            let _ = writeln!(out, "{indent}<!DOCTYPE {name}>");
        }
        NodeData::Comment { contents } => {
            let _ = writeln!(out, "{indent}<!--{contents}-->");
        }
        NodeData::ProcessingInstruction { target, .. } => {
            let _ = writeln!(out, "{indent}<?{target}?>");
        }
    }
}

/// Appends a parentless `child` to `new_parent`.
pub(crate) fn append(new_parent: &Handle, child: Handle) {
    let previous = child.parent.replace(Some(Rc::downgrade(new_parent)));
    assert!(previous.is_none(), "child already has a parent");
    new_parent.children.borrow_mut().push(child);
}

/// Returns the parent of `target` and `target`'s index among its children.
pub(crate) fn get_parent_and_index(target: &Handle) -> Option<(Handle, usize)> {
    let weak = target.parent.take()?;
    let parent = weak.upgrade().expect("dangling weak pointer");
    target.parent.set(Some(weak));
    let index = parent
        .children
        .borrow()
        .iter()
        .position(|child| Rc::ptr_eq(child, target))
        .expect("have parent but not among its children");
    Some((parent, index))
}

/// Appends `text` to `prev` if it is a text node; returns whether it did.
pub(crate) fn append_to_existing_text(prev: &Handle, text: &str) -> bool {
    match &prev.data {
        NodeData::Text { contents } => {
            contents.borrow_mut().push_slice(text);
            true
        }
        _ => false,
    }
}

/// Detaches `target` from its parent, if any.
pub(crate) fn remove_from_parent(target: &Handle) {
    if let Some((parent, index)) = get_parent_and_index(target) {
        parent.children.borrow_mut().remove(index);
        target.parent.set(None);
    }
}
