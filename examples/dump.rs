// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Parses HTML and prints its tree in the text format of the tree construction tests of html5lib and
//! web-platform-tests (the lines under their `#document` heading).
//!
//! ```text
//! cargo run --release --example dump -- [--scripting] [--fragment CONTEXT] [FILE]
//! echo '<p>Hello<b>world' | cargo run --release --example dump
//! ```
//!
//! The input is FILE, or standard input. With `--fragment CONTEXT` the input is parsed as the content of that
//! element, as the tests' `#document-fragment` heading says: `td`, or `svg path`, or `math mi`.

use std::io::{Read, Write};

fn main() {
    let mut scripting = false;
    let mut fragment: Option<String> = None;
    let mut file: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--scripting" => scripting = true,
            "--fragment" => fragment = Some(args.next().unwrap_or_else(|| usage())),
            "-h" | "--help" => usage(),
            _ if file.is_none() && !a.starts_with("--") => file = Some(a),
            _ => usage(),
        }
    }
    let mut input = Vec::new();
    let read = match &file {
        Some(path) => std::fs::File::open(path).and_then(|mut f| f.read_to_end(&mut input)),
        None => std::io::stdin().read_to_end(&mut input),
    };
    if let Err(e) = read {
        eprintln!("dump: cannot read the input: {e}");
        std::process::exit(1);
    }
    let options = html5_parser::Options { scripting };
    let doc = match fragment {
        None => html5_parser::parse_with(&input, &options),
        Some(context) => {
            let (namespace, name) = if let Some(n) = context.strip_prefix("svg ") {
                (html5_parser::Namespace::Svg, n)
            } else if let Some(n) = context.strip_prefix("math ") {
                (html5_parser::Namespace::MathMl, n)
            } else {
                (html5_parser::Namespace::Html, context.as_str())
            };
            if name.is_empty() {
                usage();
            }
            html5_parser::parse_fragment(&input, &html5_parser::Context { name: name.as_bytes(), namespace }, &options)
        }
    };
    let _ = std::io::stdout().write_all(doc.dump().as_bytes());
}

fn usage() -> ! {
    eprintln!("usage: dump [--scripting] [--fragment CONTEXT] [FILE]   (CONTEXT: td, svg path, math mi, ...)");
    std::process::exit(2);
}
