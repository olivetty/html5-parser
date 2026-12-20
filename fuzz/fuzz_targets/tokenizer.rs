// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT
#![no_main]

//! The tokenizer on any bytes. The first byte picks the state (low 3 bits, six states), whether CDATA sections are
//! allowed (bit 3) and the last start tag (high 4 bits); the rest is the input. Every input must end within
//! `2 * length + 8` tokens, with characters that are never empty and tags whose names never are.

use html5_parser::{State, Token, Tokenizer};
use libfuzzer_sys::fuzz_target;

const LAST: [&[u8]; 8] = [b"", b"title", b"textarea", b"style", b"xmp", b"script", b"noscript", b"plaintext"];

fuzz_target!(|data: &[u8]| {
    let Some((&first, input)) = data.split_first() else { return };
    let state = match first & 7 {
        0 => State::Data,
        1 => State::Rcdata,
        2 => State::Rawtext,
        3 => State::ScriptData,
        4 => State::Plaintext,
        _ => State::CdataSection,
    };
    let mut t = Tokenizer::new(input);
    t.set_state(state);
    t.set_cdata_allowed(first & 8 != 0);
    t.set_last_start_tag(LAST[(first >> 4) as usize % LAST.len()]);
    let mut count = 0usize;
    while let Some(token) = t.next_token() {
        count += 1;
        assert!(count <= 2 * input.len() + 8, "more tokens than the input can hold");
        match token {
            Token::Characters(c) => assert!(!c.is_empty()),
            Token::StartTag { name, attributes, .. } => {
                assert!(!name.is_empty());
                for a in attributes {
                    let _ = (a.name, a.value);
                }
            }
            Token::EndTag { name } => assert!(!name.is_empty()),
            _ => {}
        }
    }
});
