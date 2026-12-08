//! A small CSS subset: parsing, selector matching and the cascade.
//!
//! Phase 2 ships an intentionally limited engine: type / class / id and
//! descendant selectors, plus a `property: value` cascade with specificity and
//! inline-style override. A full engine (`stylo`) is tracked in `PLAN.md`.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use crate::dom::{Handle, Node};

/// A compound selector such as `div.note#main`.
#[derive(Debug, Default, Clone)]
struct Compound {
    type_name: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

/// A descendant-combined selector such as `article p.note`.
#[derive(Debug, Default, Clone)]
struct Selector {
    parts: Vec<Compound>,
}

impl Selector {
    fn specificity(&self) -> usize {
        self.parts
            .iter()
            .map(|compound| {
                usize::from(compound.id.is_some()) * 100
                    + compound.classes.len() * 10
                    + usize::from(compound.type_name.is_some())
            })
            .sum()
    }

    fn matches(&self, node: &Node, ancestors: &[Handle]) -> bool {
        let Some((subject, descendants)) = self.parts.split_last() else {
            return false;
        };
        if !compound_matches(subject, node) {
            return false;
        }

        let mut cursor = ancestors.len();
        for part in descendants.iter().rev() {
            let mut matched = false;
            while cursor > 0 {
                cursor -= 1;
                if compound_matches(part, &ancestors[cursor]) {
                    matched = true;
                    break;
                }
            }
            if !matched {
                return false;
            }
        }
        true
    }
}

fn compound_matches(compound: &Compound, node: &Node) -> bool {
    if let Some(type_name) = &compound.type_name {
        match node.local_name() {
            Some(name) if name.eq_ignore_ascii_case(type_name) => {}
            _ => return false,
        }
    }

    if let Some(id) = &compound.id {
        let actual = node.attribute("id");
        if actual.as_deref() != Some(id.as_str()) {
            return false;
        }
    }

    if !compound.classes.is_empty() {
        let classes = node.attribute("class").unwrap_or_default();
        let present: Vec<&str> = classes.split_whitespace().collect();
        if !compound
            .classes
            .iter()
            .all(|want| present.contains(&want.as_str()))
        {
            return false;
        }
    }

    true
}

/// A single `property: value` declaration.
#[derive(Debug, Clone)]
struct Declaration {
    name: String,
    value: String,
}

/// A selector plus its declarations.
#[derive(Debug, Clone)]
struct Rule {
    selector: Selector,
    declarations: Vec<Declaration>,
    order: usize,
}

/// A parsed stylesheet.
#[derive(Debug, Default, Clone)]
pub(crate) struct Stylesheet {
    rules: Vec<Rule>,
}

impl Stylesheet {
    pub(crate) fn parse(css: &str) -> Self {
        let owned = strip_comments(css);
        let mut rules = Vec::new();
        let mut order = 0;
        let mut rest = owned.as_str();

        while let Some(open) = rest.find('{') {
            let selector_text = rest[..open].trim();
            let after_open = &rest[open + 1..];
            let Some(close) = after_open.find('}') else {
                break;
            };
            let body = &after_open[..close];
            rest = &after_open[close + 1..];

            if selector_text.is_empty() || selector_text.starts_with('@') {
                continue;
            }

            let declarations = parse_declarations(body);
            for selector in selector_text.split(',') {
                if let Some(selector) = parse_selector(selector.trim()) {
                    rules.push(Rule {
                        selector,
                        declarations: declarations.clone(),
                        order,
                    });
                    order += 1;
                }
            }
        }

        Self { rules }
    }
}

fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        match rest[start + 2..].find("*/") {
            Some(end) => rest = &rest[start + 2 + end + 2..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn parse_declarations(body: &str) -> Vec<Declaration> {
    body.split(';')
        .filter_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            let name = name.trim().to_ascii_lowercase();
            let value = value.trim().to_string();
            if name.is_empty() || value.is_empty() {
                return None;
            }
            Some(Declaration { name, value })
        })
        .collect()
}

fn parse_selector(text: &str) -> Option<Selector> {
    let parts = text
        .split_whitespace()
        .map(parse_compound)
        .collect::<Option<Vec<_>>>()?;
    if parts.is_empty() {
        return None;
    }
    Some(Selector { parts })
}

fn parse_compound(text: &str) -> Option<Compound> {
    if text.is_empty() {
        return None;
    }

    let bytes = text.as_bytes();
    let mut compound = Compound::default();
    let mut index = 0;

    let start = index;
    while index < bytes.len() && bytes[index] != b'.' && bytes[index] != b'#' {
        index += 1;
    }
    let type_name = &text[start..index];
    if !type_name.is_empty() && type_name != "*" {
        compound.type_name = Some(type_name.to_ascii_lowercase());
    }

    while index < bytes.len() {
        let marker = bytes[index];
        index += 1;
        let name_start = index;
        while index < bytes.len() && bytes[index] != b'.' && bytes[index] != b'#' {
            index += 1;
        }
        let name = &text[name_start..index];
        if name.is_empty() {
            return None;
        }
        match marker {
            b'.' => compound.classes.push(name.to_string()),
            b'#' => compound.id = Some(name.to_string()),
            _ => return None,
        }
    }

    Some(compound)
}

/// Cascades the stylesheets (plus any inline `style` attribute) for `node`.
pub(crate) fn compute_style(
    node: &Node,
    ancestors: &[Handle],
    sheets: &[Stylesheet],
) -> BTreeMap<String, String> {
    const ORDER_STRIDE: usize = 1 << 20;
    let mut best: BTreeMap<String, (usize, usize, String)> = BTreeMap::new();

    for (sheet_index, sheet) in sheets.iter().enumerate() {
        for rule in &sheet.rules {
            if !rule.selector.matches(node, ancestors) {
                continue;
            }
            let specificity = rule.selector.specificity();
            let order = sheet_index * ORDER_STRIDE + rule.order;
            for declaration in &rule.declarations {
                match best.entry(declaration.name.clone()) {
                    Entry::Occupied(mut entry) => {
                        let current = entry.get();
                        if (specificity, order) > (current.0, current.1) {
                            entry.insert((specificity, order, declaration.value.clone()));
                        }
                    }
                    Entry::Vacant(entry) => {
                        entry.insert((specificity, order, declaration.value.clone()));
                    }
                }
            }
        }
    }

    if let Some(inline) = node.attribute("style") {
        for declaration in parse_declarations(&inline) {
            best.insert(
                declaration.name,
                (usize::MAX, usize::MAX, declaration.value),
            );
        }
    }

    best.into_iter()
        .map(|(name, (_, _, value))| (name, value))
        .collect()
}
