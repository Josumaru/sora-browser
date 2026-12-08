#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod dom;
mod html;

pub use dom::{Document, Handle, Node, NodeData};
pub use html::parse;
/// The document quirks mode, re-exported for callers of [`Document::quirks_mode`].
pub use html5ever::tree_builder::QuirksMode;

#[cfg(test)]
mod tests {
    use super::parse;

    #[test]
    fn parses_element_tree_and_attributes() {
        let doc = parse(r#"<div id="a"><p>hi <b>there</b></p></div>"#);
        let dump = doc.dump();
        assert!(dump.contains("<html"), "dump was:\n{dump}");
        assert!(dump.contains("<div id=\"a\">"), "dump was:\n{dump}");
        assert!(dump.contains("<b>"), "dump was:\n{dump}");
        assert!(dump.contains("\"hi\""), "dump was:\n{dump}");
    }

    #[test]
    fn records_doctype() {
        let doc = parse("<!DOCTYPE html><html><body>x</body></html>");
        assert!(doc.dump().contains("<!DOCTYPE html>"));
    }

    #[test]
    fn builder_auto_inserts_structure() {
        let doc = parse("<title>t</title>");
        let dump = doc.dump();
        assert!(dump.contains("<head>"), "dump was:\n{dump}");
        assert!(dump.contains("<title>"), "dump was:\n{dump}");
    }

    #[test]
    fn elements_are_reachable_by_walking() {
        let doc = parse("<ul><li>one</li><li>two</li></ul>");
        let items = find_all(doc.root(), "li");
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].text_content(), "one");
        assert_eq!(items[1].text_content(), "two");
    }

    fn find_all(node: &crate::Handle, name: &str) -> Vec<crate::Handle> {
        let mut found = Vec::new();
        if node.local_name().as_deref() == Some(name) {
            found.push(node.clone());
        }
        for child in node.children.borrow().iter() {
            found.extend(find_all(child, name));
        }
        found
    }
}
