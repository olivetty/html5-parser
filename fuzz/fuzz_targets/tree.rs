// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT
#![no_main]

//! The tree builder on any bytes. The first byte picks the scripting flag (bit 0) and the parse: a document, or a
//! fragment in one of 12 contexts (the rest of the byte). Every tree must hold together (`check_tree`: each node is
//! reached once, parent and sibling links agree) and its dump must not panic.

use html5_parser::{parse_fragment, parse_with, Context, Namespace, Options};
use libfuzzer_sys::fuzz_target;

#[path = "../../tests/common/check.rs"]
mod check;

const CONTEXTS: [(&[u8], Namespace); 12] = [
    (b"div", Namespace::Html),
    (b"body", Namespace::Html),
    (b"html", Namespace::Html),
    (b"table", Namespace::Html),
    (b"tbody", Namespace::Html),
    (b"tr", Namespace::Html),
    (b"td", Namespace::Html),
    (b"select", Namespace::Html),
    (b"template", Namespace::Html),
    (b"script", Namespace::Html),
    (b"svg", Namespace::Svg),
    (b"annotation-xml", Namespace::MathMl),
];

fuzz_target!(|data: &[u8]| {
    let Some((&first, input)) = data.split_first() else { return };
    let options = Options { scripting: first & 1 != 0 };
    let pick = (first >> 1) as usize % (CONTEXTS.len() + 1);
    let doc = if pick == 0 {
        parse_with(input, &options)
    } else {
        let (name, namespace) = CONTEXTS[pick - 1];
        parse_fragment(input, &Context { name, namespace }, &options)
    };
    check::check_tree(&doc);
    // A tree nested very deep prints a line of its own depth: leave those to the tests.
    if doc.node_count() < 2_000 {
        let _ = doc.dump();
    }
});
