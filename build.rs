// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Writes the plain Rattle files of `src/` (`*.rt`) for rustc: the same text without the lines that only Rattle's
//! compiler reads (`#[total]`, `#[derive(Drop)]`, `requires`, `ensures`), and with the `//!` lines of a module as plain
//! comments, since `include!` takes no inner ones. So `cargo` builds the code that Rattle's proved build proves, and
//! needs no Rattle to do it. The results go to `OUT_DIR`, and `src/lib.rs` includes them.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = std::env::var("OUT_DIR").expect("OUT_DIR");
    for name in ["html_tables", "tokenizer", "tree", "tree_tables"] {
        let from = format!("src/{name}.rt");
        println!("cargo:rerun-if-changed={from}");
        let text = std::fs::read_to_string(&from).unwrap_or_else(|e| panic!("cannot read {from}: {e}"));
        let mut out = String::new();
        for line in text.lines() {
            let t = line.trim_start();
            if t == "#[total]" || t == "#[derive(Drop)]" || t.starts_with("requires ") || t.starts_with("ensures ") {
                continue;
            }
            // `include!` takes items only, so the module's own doc lines become plain comments.
            match line.strip_prefix("//!") {
                Some(rest) => {
                    out.push_str("//");
                    out.push_str(rest);
                }
                None => out.push_str(line),
            }
            out.push('\n');
        }
        std::fs::write(format!("{dir}/{name}.rs"), out).unwrap_or_else(|e| panic!("cannot write {name}.rs: {e}"));
    }
}
