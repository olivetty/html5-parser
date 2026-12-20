// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Times the tokenizer or the whole parser on a file held in memory.
//!
//! ```text
//! cargo run --release --example bench -- tokenize|parse FILE [ROUNDS]
//! ```
//!
//! One round that is not timed, and then `ROUNDS` timed rounds (50 by default). Each round tokenizes the whole file
//! (counting the tokens that are not characters) or parses it (and frees the tree); the count of the nodes is taken in
//! the round that is not timed. It prints the size of the file, the count and the speed over all timed rounds in MB/s
//! (10^6 bytes per second), and then each round's own speed in order. The reading of the file is not timed.
//! The same file builds with Rattle (`bazel build //:bench`), so the compiler's proved build can be timed too.

use html5_parser::{parse, Token, Tokenizer};
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 || (args[1] != "tokenize" && args[1] != "parse") {
        eprintln!("usage: bench tokenize|parse FILE [ROUNDS]");
        std::process::exit(2);
    }
    let rounds: usize = if args.len() > 3 { args[3].parse().unwrap_or(50) } else { 50 };
    let bytes = match std::fs::read(&args[2]) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("bench: cannot read {}: {e}", args[2]);
            std::process::exit(1);
        }
    };
    let tokenizing = args[1] == "tokenize";
    // One round, not timed: it takes the count, and warms the allocator.
    let round = |bytes: &[u8]| -> usize {
        if tokenizing {
            let mut t = Tokenizer::new(bytes);
            let mut count = 0;
            while let Some(token) = t.next_token() {
                if !matches!(token, Token::Characters(_)) {
                    count += 1;
                }
            }
            count
        } else {
            parse(bytes).node_count()
        }
    };
    let count = round(&bytes);
    let mut each = Vec::new();
    let start = Instant::now();
    for _ in 0..rounds {
        let one = Instant::now();
        round(&bytes);
        each.push(one.elapsed().as_secs_f64());
    }
    let seconds = start.elapsed().as_secs_f64();
    let what = if tokenizing { "tokens" } else { "nodes" };
    let speed = |s: f64| bytes.len() as f64 / s / 1e6;
    println!("{} bytes, {} {}, {:.1} MB/s", bytes.len(), count, what, speed(seconds / rounds as f64));
    let list: Vec<String> = each.iter().map(|s| format!("{:.1}", speed(*s))).collect();
    println!("rounds: {}", list.join(" "));
}
