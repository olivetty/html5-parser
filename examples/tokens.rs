// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Prints the tokens that the tokenizer reads from an input, one per line.
//!
//! ```text
//! cargo run --release --example tokens -- [--hex] [--state STATE] [--last-start-tag NAME] [--cdata] [FILE]
//! echo '<p class=a>x &amp; y</p>' | cargo run --release --example tokens
//! ```
//!
//! The input is FILE, or standard input. STATE is `data` (the default), `rcdata`, `rawtext`, `script-data`,
//! `plaintext` or `cdata-section`; NAME is the name of the last start tag (see `Tokenizer::set_last_start_tag`);
//! `--cdata` lets `<![CDATA[` open a CDATA section. The lines are `C "text"`, `S name self-closing attr="value"...`,
//! `E name`, `M "comment"`, `D name public system quirks` and `P target data`. With `--hex` every string is its bytes
//! in hexadecimal, and `~` stands for a DOCTYPE part that is missing: the form that `tools/html5lib.py` reads.

use html5_parser::{State, Token, Tokenizer};
use std::io::{Read, Write};

fn text(hex: bool, bytes: &[u8]) -> String {
    if hex {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    } else {
        format!("{:?}", String::from_utf8_lossy(bytes))
    }
}

fn part(hex: bool, bytes: Option<&[u8]>) -> String {
    match bytes {
        Some(b) => text(hex, b),
        None => "~".to_string(),
    }
}

fn main() {
    let mut hex = false;
    let mut state = State::Data;
    let mut last: Vec<u8> = Vec::new();
    let mut cdata = false;
    let mut file: Option<String> = None;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--hex" => hex = true,
            "--cdata" => cdata = true,
            "--state" => {
                state = match args.next().unwrap_or_else(|| usage()).as_str() {
                    "data" => State::Data,
                    "rcdata" => State::Rcdata,
                    "rawtext" => State::Rawtext,
                    "script-data" => State::ScriptData,
                    "plaintext" => State::Plaintext,
                    "cdata-section" => State::CdataSection,
                    _ => usage(),
                }
            }
            "--last-start-tag" => last = args.next().unwrap_or_else(|| usage()).into_bytes(),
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
        eprintln!("tokens: cannot read the input: {e}");
        std::process::exit(1);
    }
    let mut tokenizer = Tokenizer::new(&input);
    tokenizer.set_state(state);
    tokenizer.set_last_start_tag(&last);
    tokenizer.set_cdata_allowed(cdata);
    let mut out = String::new();
    while let Some(token) = tokenizer.next_token() {
        match token {
            Token::Characters(c) => out.push_str(&format!("C {}\n", text(hex, c))),
            Token::StartTag { name, self_closing, attributes } => {
                out.push_str(&format!("S {} {}", text(hex, name), u8::from(self_closing)));
                for a in attributes {
                    out.push_str(&format!(" {}={}", text(hex, a.name), text(hex, a.value)));
                }
                out.push('\n');
            }
            Token::EndTag { name } => out.push_str(&format!("E {}\n", text(hex, name))),
            Token::Comment(c) => out.push_str(&format!("M {}\n", text(hex, c))),
            Token::Doctype { name, public_id, system_id, force_quirks } => out.push_str(&format!(
                "D {} {} {} {}\n",
                part(hex, name),
                part(hex, public_id),
                part(hex, system_id),
                u8::from(force_quirks)
            )),
            Token::ProcessingInstruction { target, data } => {
                out.push_str(&format!("P {} {}\n", text(hex, target), text(hex, data)))
            }
        }
    }
    let _ = std::io::stdout().write_all(out.as_bytes());
}

fn usage() -> ! {
    eprintln!("usage: tokens [--hex] [--state STATE] [--last-start-tag NAME] [--cdata] [FILE]");
    std::process::exit(2);
}
