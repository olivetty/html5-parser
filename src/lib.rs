// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! An HTML5 parser: the tokenizer and the tree construction of the WHATWG HTML Standard, written in plain Rattle and
//! built by cargo with rustc, or by the Rattle compiler, which proves that it never aborts and that it ends.
//!
//! * [`parse`] and [`parse_with`] parse a document, and [`parse_fragment`] a fragment (as `innerHTML` does), into a
//!   [`Document`]: an arena of nodes that you walk through [`Node`] handles.
//! * [`Tokenizer`] reads the tokens of an input, with no tree.
//! * [`Document::dump`] writes a tree in the text format of html5lib's and web-platform-tests' tree tests.
//!
//! Scripting is off: no script runs, and ([`Options::scripting`]) only decides how `noscript` is parsed.
//!
//! ```
//! let doc = html5_parser::parse(b"<ul><li>one<li>two</ul>");
//! let body = doc.root().last_child().unwrap().last_child().unwrap(); // html, then body
//! assert_eq!(body.name(), b"body");
//! let list = body.first_child().unwrap();
//! let items: Vec<&[u8]> = list.children().map(|li| li.first_child().unwrap().data()).collect();
//! assert_eq!(items, [b"one", b"two"]);
//! ```

// The proved files. `build.rs` strips the lines that only Rattle reads (`#[total]`, `requires`, `ensures`) from
// `src/*.rt` and writes them to OUT_DIR; the Rattle build reads the same `.rt` files whole, from `src/lib.rt`.
// They are written in Rattle's style (labelled `while` loops, no iterators), so rustc's style lints do not apply, and
// a parameter that only a stripped contract reads looks unused.
#[allow(dead_code, unused_labels, unused_variables, clippy::all)]
mod html_tables {
    include!(concat!(env!("OUT_DIR"), "/html_tables.rs"));
}
#[allow(dead_code, unused_labels, unused_variables, clippy::all)]
mod tokenizer {
    include!(concat!(env!("OUT_DIR"), "/tokenizer.rs"));
}
#[allow(dead_code, unused_labels, unused_variables, clippy::all)]
mod tree_tables {
    include!(concat!(env!("OUT_DIR"), "/tree_tables.rs"));
}
#[allow(dead_code, unused_labels, unused_variables, clippy::all)]
mod tree {
    include!(concat!(env!("OUT_DIR"), "/tree.rs"));
}

mod document;
mod dump;
mod tokens;

pub use document::{
    parse, parse_fragment, parse_with, Attribute, AttributeNamespace, Attributes, Children, Context, Descendants,
    Document, Namespace, Node, NodeId, NodeKind, Options, QuirksMode,
};
pub use tokens::{State, Token, TokenAttribute, TokenAttributes, Tokenizer};

// The snippets of README.md are compiled and run as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadmeDoctests;
