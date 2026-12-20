// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The tokenizer of the HTML standard, on its own.
//!
//! A real parse never uses it alone: the tree builder switches the tokenizer's state after some start tags (`title`
//! and `textarea` read text, `script` reads script data), and allows CDATA sections only inside SVG and MathML. The
//! standalone tokenizer starts in the state that you give it ([`Tokenizer::set_state`]), as the html5lib tokenizer
//! tests do, and reads on in that state's rules; it changes state only as the tokenizer's own rules say.

use crate::tokenizer as raw;

/// A state that a standalone tokenizer can be started in (the html5lib tests' "initial states").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The data state (the default).
    Data,
    /// The RCDATA state: where `title` and `textarea` read their text.
    Rcdata,
    /// The RAWTEXT state: where `style`, `xmp`, `iframe`, `noembed` and `noframes` read their text.
    Rawtext,
    /// The script data state.
    ScriptData,
    /// The PLAINTEXT state: all the rest of the input is text.
    Plaintext,
    /// The CDATA section state.
    CdataSection,
}

/// One attribute of a tag token: its name and its value, with the character references of the value decoded. The
/// name is as the tokenizer has it, lowercased. A name that a tag repeats is given once, with its first value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenAttribute<'a> {
    pub name: &'a [u8],
    pub value: &'a [u8],
}

/// The attributes of a start tag, in the order of the input.
#[derive(Clone, Debug)]
pub struct TokenAttributes<'a> {
    bytes: &'a [u8],
    spans: &'a [usize],
    at: usize,
}

impl<'a> Iterator for TokenAttributes<'a> {
    type Item = TokenAttribute<'a>;

    fn next(&mut self) -> Option<TokenAttribute<'a>> {
        if self.at + 2 >= self.spans.len() {
            return None;
        }
        let (a, b, c) = (self.spans[self.at], self.spans[self.at + 1], self.spans[self.at + 2]);
        self.at += 3;
        if a <= b && b <= c && c <= self.bytes.len() {
            Some(TokenAttribute { name: &self.bytes[a..b], value: &self.bytes[b..c] })
        } else {
            None
        }
    }
}

/// A token. The bytes are those of the input (UTF-8 where the input is), with the character references decoded and
/// the characters of the standard's replacement rules (a NUL in a name becomes U+FFFD, and so on) applied.
#[derive(Clone, Debug)]
pub enum Token<'a> {
    /// Characters: the longest run that the tokenizer read before the next token.
    Characters(&'a [u8]),
    /// A start tag: its name (lowercased), whether it ended `/>`, and its attributes.
    StartTag { name: &'a [u8], self_closing: bool, attributes: TokenAttributes<'a> },
    /// An end tag: its name (lowercased). Attributes of an end tag are read and dropped.
    EndTag { name: &'a [u8] },
    /// A comment: its data.
    Comment(&'a [u8]),
    /// A DOCTYPE: its name, public identifier and system identifier if it has them, and whether the standard says
    /// that it forces quirks mode.
    Doctype { name: Option<&'a [u8]>, public_id: Option<&'a [u8]>, system_id: Option<&'a [u8]>, force_quirks: bool },
    /// A processing instruction `<?target data>`, as the tokenizer states 13.2.5.72 to 13.2.5.76 of the standard read
    /// it. If the target is `xml` or `xml-stylesheet` (in any case) the standard calls it an error and the token is a
    /// comment instead, with the `?` and all that follows up to the `>`.
    ProcessingInstruction { target: &'a [u8], data: &'a [u8] },
}

/// The tokenizer: a lending iterator over the tokens of one input. Each token borrows from the tokenizer and ends
/// when you call [`Tokenizer::next_token`] again.
///
/// The input is taken as UTF-8: only ASCII bytes steer the tokenizer, and every other byte passes through as it came,
/// so a byte that is not valid UTF-8 is not replaced. Each CR LF and each CR that is not before an LF is read as one
/// LF, as the standard's input stream preprocessing says: an input with a CR is copied with that change made, and any
/// other is read where it is.
///
/// ```
/// use html5_parser::{Token, Tokenizer};
/// let mut t = Tokenizer::new(b"<p class=a>x &amp; y</p>");
/// match t.next_token() {
///     Some(Token::StartTag { name, mut attributes, .. }) => {
///         assert_eq!(name, b"p");
///         let class = attributes.next().unwrap();
///         assert_eq!((class.name, class.value), (&b"class"[..], &b"a"[..]));
///     }
///     other => panic!("{other:?}"),
/// }
/// assert!(matches!(t.next_token(), Some(Token::Characters(b"x & y"))));
/// assert!(matches!(t.next_token(), Some(Token::EndTag { name: b"p" })));
/// assert!(t.next_token().is_none());
/// ```
pub struct Tokenizer<'a> {
    /// The input as it came, or if it has a CR the copy with its newlines normalized (`copied`).
    input: &'a [u8],
    copy: Vec<u8>,
    copied: bool,
    raw: raw::Tokenizer,
    /// The kind of the token that follows the characters just returned: `NO_TOKEN` if none.
    pending: u8,
}

impl<'a> Tokenizer<'a> {
    /// A tokenizer over `input`, in the data state.
    pub fn new(input: &'a [u8]) -> Tokenizer<'a> {
        let copied = has_cr(input);
        let copy = if copied { raw::newlines(input) } else { Vec::new() };
        Tokenizer { input, copy, copied, raw: raw::new(), pending: raw::NO_TOKEN }
    }

    /// Sets the state that the next token is read in. Call it before the first token.
    pub fn set_state(&mut self, state: State) {
        self.raw.state = match state {
            State::Data => raw::DATA,
            State::Rcdata => raw::RCDATA,
            State::Rawtext => raw::RAWTEXT,
            State::ScriptData => raw::SCRIPT_DATA,
            State::Plaintext => raw::PLAINTEXT,
            State::CdataSection => raw::CDATA_SECTION,
        };
    }

    /// Sets the name of the "last start tag", which decides whether an end tag in the RCDATA, RAWTEXT and script data
    /// states is an appropriate one (`</title>` ends text only if the last start tag was `title`). A real parse
    /// sets it by itself; for a standalone tokenizer that starts in one of those states, give it.
    pub fn set_last_start_tag(&mut self, name: &[u8]) {
        self.raw.last_start = name.to_vec();
    }

    /// Whether `<![CDATA[` opens a CDATA section (as it does in SVG and MathML content) or is a bogus comment (as it
    /// is in HTML content, the default).
    pub fn set_cdata_allowed(&mut self, allowed: bool) {
        self.raw.foreign = allowed;
    }

    /// The next token, or `None` at the end of the input (and ever after).
    pub fn next_token(&mut self) -> Option<Token<'_>> {
        let kind = if self.pending != raw::NO_TOKEN {
            let k = self.pending;
            self.pending = raw::NO_TOKEN;
            k
        } else {
            let k = if self.copied { raw::next(&mut self.raw, &self.copy) } else { raw::next(&mut self.raw, self.input) };
            if !self.raw.text.is_empty() {
                self.pending = k;
                return Some(Token::Characters(&self.raw.text));
            }
            k
        };
        let t = &self.raw;
        match kind {
            raw::START_TAG => Some(Token::StartTag {
                name: &t.name,
                self_closing: t.flags & raw::SELF_CLOSING != 0,
                attributes: TokenAttributes { bytes: &t.attrs, spans: &t.spans, at: 0 },
            }),
            raw::END_TAG => Some(Token::EndTag { name: &t.name }),
            raw::COMMENT_TOKEN => Some(Token::Comment(&t.data)),
            raw::DOCTYPE_TOKEN => Some(Token::Doctype {
                name: if t.flags & raw::HAS_NAME != 0 { Some(&t.name) } else { None },
                public_id: if t.flags & raw::HAS_PUBLIC != 0 { Some(&t.data) } else { None },
                system_id: if t.flags & raw::HAS_SYSTEM != 0 { Some(&t.system) } else { None },
                force_quirks: t.flags & raw::FORCE_QUIRKS != 0,
            }),
            raw::PI_TOKEN => Some(Token::ProcessingInstruction { target: &t.name, data: &t.data }),
            _ => None,
        }
    }
}

/// Whether the input has a CR, which the standard's input stream preprocessing rewrites (13.2.3.5).
pub(crate) fn has_cr(input: &[u8]) -> bool {
    input.contains(&b'\r')
}
