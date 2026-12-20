// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! A tree as text, in the format of the tree construction tests of html5lib and web-platform-tests (the lines under
//! their `#document` heading).

use crate::document::{AttributeNamespace, Document, Namespace, Node, NodeKind};

impl Document {
    /// The tree in the format of html5lib's and web-platform-tests' tree construction tests: one node per line, each
    /// line `| ` and two spaces for each level of depth, then `<name>` for an element (`<svg name>` and `<math name>`
    /// in foreign content), `"text"`, `<!-- comment -->`, `<!DOCTYPE name "public" "system">` or `<?target data?>`.
    /// An element's attributes follow it one level deeper, sorted by name, as `name="value"` (`xlink href="..."` for
    /// a namespaced one); a `template` element has a line `content` and its contents under that. A fragment prints
    /// the children of its root. A byte that is not UTF-8 shows as U+FFFD.
    ///
    /// ```
    /// let doc = html5_parser::parse(b"<!doctype html><title>t</title><a href=/x>y");
    /// print!("{}", doc.dump());
    /// // | <!DOCTYPE html>
    /// // | <html>
    /// // |   <head>
    /// // |     <title>
    /// // |       "t"
    /// // |   <body>
    /// // |     <a>
    /// // |       href="/x"
    /// // |       "y"
    /// ```
    pub fn dump(&self) -> String {
        let mut out = String::new();
        // The tree is walked with a stack of what is left to print, so that a document nested a million deep is
        // printed too. A well-formed tree has each node on the stack once; the budget ends the walk even if not.
        let mut budget = self.node_count() + 1;
        let mut stack: Vec<(Node<'_>, usize)> = Vec::new();
        push_children(self.root(), 0, &mut stack, &mut budget);
        while let Some((node, depth)) = stack.pop() {
            if let Some((parent, below)) = write_node(node, depth, &mut out) {
                push_children(parent, below, &mut stack, &mut budget);
            }
        }
        out
    }
}

/// Puts the children of `parent` on the stack, the last first, so that the first is printed first.
fn push_children<'a>(parent: Node<'a>, depth: usize, stack: &mut Vec<(Node<'a>, usize)>, budget: &mut usize) {
    let mut child = parent.last_child();
    while let Some(node) = child {
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        stack.push((node, depth));
        child = node.previous_sibling();
    }
}

fn line(depth: usize, text: &str, out: &mut String) {
    out.push_str("| ");
    for _ in 0..depth {
        out.push_str("  ");
    }
    out.push_str(text);
    out.push('\n');
}

fn lossy(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Prints one node's own lines. Returns the node whose children come next, and their depth.
fn write_node<'a>(node: Node<'a>, depth: usize, out: &mut String) -> Option<(Node<'a>, usize)> {
    match node.kind() {
        NodeKind::Text => {
            line(depth, &format!("\"{}\"", lossy(node.data())), out);
            None
        }
        NodeKind::Comment => {
            line(depth, &format!("<!-- {} -->", lossy(node.data())), out);
            None
        }
        NodeKind::ProcessingInstruction => {
            line(depth, &format!("<?{} {}?>", lossy(node.name()), lossy(node.data())), out);
            None
        }
        NodeKind::Doctype => {
            let name = lossy(node.name());
            if node.public_id().is_some() || node.system_id().is_some() {
                let public = lossy(node.public_id().unwrap_or(b""));
                let system = lossy(node.system_id().unwrap_or(b""));
                line(depth, &format!("<!DOCTYPE {name} \"{public}\" \"{system}\">"), out);
            } else {
                line(depth, &format!("<!DOCTYPE {name}>"), out);
            }
            None
        }
        NodeKind::Element => {
            let prefix = match node.namespace() {
                Some(Namespace::Svg) => "svg ",
                Some(Namespace::MathMl) => "math ",
                _ => "",
            };
            line(depth, &format!("<{}{}>", prefix, lossy(node.name())), out);
            let mut attrs: Vec<String> = Vec::new();
            for a in node.attributes() {
                let space = match a.namespace {
                    AttributeNamespace::XLink => "xlink ",
                    AttributeNamespace::Xml => "xml ",
                    AttributeNamespace::Xmlns => "xmlns ",
                    AttributeNamespace::None => "",
                };
                attrs.push(format!("{}{}\u{0}{}", space, lossy(a.name), lossy(a.value)));
            }
            attrs.sort();
            for a in attrs {
                let mut parts = a.splitn(2, '\u{0}');
                let name = parts.next().unwrap_or("");
                let value = parts.next().unwrap_or("");
                line(depth + 1, &format!("{name}=\"{value}\""), out);
            }
            match node.template_contents() {
                Some(contents) => {
                    line(depth + 1, "content", out);
                    Some((contents, depth + 2))
                }
                None => Some((node, depth + 1)),
            }
        }
        NodeKind::Document | NodeKind::TemplateContents => Some((node, depth)),
    }
}
