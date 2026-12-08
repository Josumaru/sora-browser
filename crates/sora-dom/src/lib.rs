#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod css;
mod dom;
mod html;

pub use dom::{ComputedStyle, Document, Handle, Node, NodeData, StyledDocument};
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
    fn applies_embedded_style_with_specificity() {
        let doc = parse(
            r#"<style>div { color: blue; } .note { color: green; } #x { color: red; }</style><div id="x" class="note">hi</div>"#,
        );
        let dump = doc.styled_dump();
        let div = dump
            .lines()
            .find(|line| line.contains(r#"id="x""#))
            .expect("div line present");
        assert!(div.contains("color: red;"), "div line was: {div}");
        assert!(!div.contains("color: green;"), "div line was: {div}");
    }

    #[test]
    fn descendant_selector_and_inline_override() {
        let doc = parse(r#"<div><p style="color: purple">x</p></div>"#);
        let dump = doc.styled_dump_with("div p { font-size: 20px; }");
        assert!(dump.contains("font-size: 20px;"), "dump was:\n{dump}");
        assert!(dump.contains("color: purple;"), "dump was:\n{dump}");
    }

    #[test]
    fn class_selector_matches_token_list() {
        let doc = parse(r#"<p class="a b">x</p>"#);
        let dump = doc.styled_dump_with(".b { font-weight: bold; }");
        assert!(dump.contains("font-weight: bold;"), "dump was:\n{dump}");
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
