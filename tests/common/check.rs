// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The check that a tree holds together, used by `tests/hostile.rs` and by the fuzz target `tree`.

use html5_parser::{Document, Node, NodeKind};

/// The tree holds together: every node but the document is reached once from the root (a template's contents from
/// its element), each child's parent is the node that lists it, the sibling links agree with the first and last child,
/// and the walk does not return to a node it has left. Returns how many nodes it reached.
pub fn check_tree(doc: &Document) -> usize {
    let mut seen = vec![false; doc.node_count() + 2];
    let mut stack: Vec<Node<'_>> = vec![doc.root()];
    let mut reached = 0;
    while let Some(node) = stack.pop() {
        let id = node.id();
        let slot = &mut seen[id.index()];
        assert!(!*slot, "node {id:?} is reached twice");
        *slot = true;
        reached += 1;
        let mut previous: Option<Node<'_>> = None;
        let mut child = node.first_child();
        let mut count = 0;
        while let Some(c) = child {
            assert_eq!(c.parent(), Some(node), "a child's parent is not the node that lists it");
            assert_eq!(c.previous_sibling(), previous, "sibling links disagree");
            assert_ne!(c.kind(), NodeKind::Document);
            assert_ne!(c.kind(), NodeKind::TemplateContents);
            stack.push(c);
            previous = Some(c);
            child = c.next_sibling();
            count += 1;
            assert!(count <= doc.node_count(), "a sibling chain that does not end");
        }
        assert_eq!(node.last_child(), previous, "the last child is not the end of the chain");
        if let Some(contents) = node.template_contents() {
            assert_eq!(node.kind(), NodeKind::Element);
            assert_eq!(contents.kind(), NodeKind::TemplateContents);
            assert_eq!(contents.parent(), None);
            stack.push(contents);
        }
    }
    reached
}
