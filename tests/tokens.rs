// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The tokenizer on its own, on inputs whose tokens were worked out by hand from the standard (13.2.5).

use html5_parser::{State, Token, Tokenizer};

/// One token as a line of text, in the forms of the example `tokens`, with each string in single quotes (a backslash,
/// a single quote and a newline are written `\\`, `\'` and `\n`).
fn show(t: &Token<'_>) -> String {
    let s = |b: &[u8]| {
        let text = String::from_utf8_lossy(b);
        format!("'{}'", text.replace('\\', "\\\\").replace('\'', "\\'").replace('\n', "\\n"))
    };
    let o = |b: &Option<&[u8]>| b.map_or("~".to_string(), s);
    match t {
        Token::Characters(c) => format!("C {}", s(c)),
        Token::StartTag { name, self_closing, attributes } => {
            let attrs: Vec<String> = attributes.clone().map(|a| format!("{}={}", s(a.name), s(a.value))).collect();
            format!("S {} {} {}", s(name), u8::from(*self_closing), attrs.join(" "))
        }
        Token::EndTag { name } => format!("E {}", s(name)),
        Token::Comment(c) => format!("M {}", s(c)),
        Token::Doctype { name, public_id, system_id, force_quirks } => {
            format!("D {} {} {} {}", o(name), o(public_id), o(system_id), u8::from(*force_quirks))
        }
        Token::ProcessingInstruction { target, data } => format!("P {} {}", s(target), s(data)),
    }
}

fn tokens_with(input: &[u8], set: impl FnOnce(&mut Tokenizer)) -> Vec<String> {
    let mut t = Tokenizer::new(input);
    set(&mut t);
    let mut out = Vec::new();
    while let Some(token) = t.next_token() {
        out.push(show(&token));
        assert!(out.len() <= input.len() * 2 + 4, "more tokens than the input can have");
    }
    // The end is for good.
    assert!(t.next_token().is_none());
    assert!(t.next_token().is_none());
    out
}

fn tokens(input: &str) -> Vec<String> {
    tokens_with(input.as_bytes(), |_| {})
}

#[test]
fn tags_attributes_and_text() {
    assert_eq!(
        tokens(r#"<P Class=a id="b" c='d' e>x &amp; y</p>"#),
        ["S 'p' 0 'class'='a' 'id'='b' 'c'='d' 'e'=''", "C 'x & y'", "E 'p'"]
    );
    assert_eq!(tokens("<br/><a b=c/>"), ["S 'br' 1 ", "S 'a' 0 'b'='c/'"]);
    // A repeated name is dropped with its value; an end tag's attributes are read and dropped.
    assert_eq!(tokens("<a x=1 x=2 X=3></a y=1>"), ["S 'a' 0 'x'='1'", "E 'a'"]);
    // Text before the end of the input is a token of its own; nothing is lost.
    assert_eq!(tokens("abc"), ["C 'abc'"]);
    assert_eq!(tokens(""), Vec::<String>::new());
    assert_eq!(tokens("a<b>c"), ["C 'a'", "S 'b' 0 ", "C 'c'"]);
    // A tag that the input ends inside of is no token (13.2.5.8 and the states after it).
    assert_eq!(tokens("x<a b"), ["C 'x'"]);
    // A NUL in a name is U+FFFD.
    assert_eq!(tokens("<a\0b>"), ["S 'a\u{fffd}b' 0 "]);
}

#[test]
fn comments_doctypes_and_processing_instructions() {
    assert_eq!(tokens("<!--a-->"), ["M 'a'"]);
    assert_eq!(tokens("<!-->"), ["M ''"]);
    assert_eq!(tokens("<!--->"), ["M ''"]);
    assert_eq!(tokens("<!--a--!>"), ["M 'a'"]);
    assert_eq!(tokens("<!--a"), ["M 'a'"]);
    assert_eq!(tokens("<!x>"), ["M 'x'"]);
    assert_eq!(tokens("</ >"), ["M ' '"]);
    assert_eq!(tokens("<!DOCTYPE html>"), ["D 'html' ~ ~ 0"]);
    assert_eq!(tokens("<!DOCTYPE>"), ["D ~ ~ ~ 1"]);
    assert_eq!(tokens(r#"<!doctype HTML public "a" 'b'>"#), ["D 'html' 'a' 'b' 0"]);
    assert_eq!(tokens(r#"<!DOCTYPE html SYSTEM "s">"#), ["D 'html' ~ 's' 0"]);
    assert_eq!(tokens("<!DOCTYPE html x>"), ["D 'html' ~ ~ 1"]);
    // The standard's processing instruction states: a target and data, except for the targets of XML, which are
    // comments.
    assert_eq!(tokens("<?target some data>"), ["P 'target' 'some data'"]);
    assert_eq!(tokens(r#"<?xml version="1.0"?>"#), [r#"M '?xml version="1.0"?'"#]);
}

#[test]
fn character_references() {
    assert_eq!(tokens("&lt;&gt;&amp;&quot;&nbsp;"), ["C '<>&\"\u{a0}'"]);
    // Numeric: decimal, hexadecimal, NUL, a surrogate, past U+10FFFF, and 0x80 to 0x9F that Windows-1252 changes.
    assert_eq!(
        tokens("&#65;&#x42;&#0;&#xD800;&#x110000;&#x80;&#x9f;&#x81;"),
        ["C 'AB\u{fffd}\u{fffd}\u{fffd}\u{20ac}\u{178}\u{81}'"]
    );
    // Two code points; a name without `;` that the standard lists (`&not`), and one that it does not (`&notit`).
    assert_eq!(tokens("&acE;"), ["C '\u{223e}\u{333}'"]);
    assert_eq!(tokens("&notit; &notin;"), ["C '\u{ac}it; \u{2209}'"]);
    assert_eq!(tokens("&nosuchname; & &#; &#x;"), ["C '&nosuchname; & &#; &#x;'"]);
    // In an attribute value, a legacy name followed by `=` or a letter stays as written.
    assert_eq!(
        tokens(r#"<a b="&amp=&ampx&amp;&notit">"#),
        ["S 'a' 0 'b'='&amp=&ampx&&notit'"]
    );
}

#[test]
fn newlines_and_bytes() {
    assert_eq!(tokens("a\r\nb\rc\n\rd"), ["C 'a\\nb\\nc\\n\\nd'"]);
    let mut t = Tokenizer::new(b"x\xff\xfey");
    match t.next_token() {
        Some(Token::Characters(c)) => assert_eq!(c, b"x\xff\xfey"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn states_of_the_tree_builder() {
    // RCDATA: markup is text, references are decoded, and only the end tag of the last start tag ends it.
    let rcdata = |t: &mut Tokenizer| {
        t.set_state(State::Rcdata);
        t.set_last_start_tag(b"title");
    };
    assert_eq!(tokens_with(b"a<b>&amp;</p></title>c", rcdata), ["C 'a<b>&</p>'", "E 'title'", "C 'c'"]);
    // Without a last start tag no end tag is appropriate.
    assert_eq!(tokens_with(b"a</title>", |t| t.set_state(State::Rcdata)), ["C 'a</title>'"]);
    // RAWTEXT: references stay as written.
    let rawtext = |t: &mut Tokenizer| {
        t.set_state(State::Rawtext);
        t.set_last_start_tag(b"style");
    };
    assert_eq!(tokens_with(b"a<b>&amp;</style>", rawtext), ["C 'a<b>&amp;'", "E 'style'"]);
    // Script data: the double escaped state hides the first `</script>`.
    let script = |t: &mut Tokenizer| {
        t.set_state(State::ScriptData);
        t.set_last_start_tag(b"script");
    };
    assert_eq!(
        tokens_with(b"<!--<script></script>--></script>x", script),
        ["C '<!--<script></script>-->'", "E 'script'", "C 'x'"]
    );
    // PLAINTEXT reads to the end.
    assert_eq!(tokens_with(b"<b>x</b>&amp;", |t| t.set_state(State::Plaintext)), ["C '<b>x</b>&amp;'"]);
    // CDATA: a section is text up to `]]>`; outside foreign content `<![CDATA[` is a bogus comment.
    assert_eq!(tokens_with(b"<![CDATA[a]]b]]>c", |t| t.set_cdata_allowed(true)), ["C 'a]]bc'"]);
    assert_eq!(tokens("<![CDATA[a]]b]]>c"), ["M '[CDATA[a]]b]]'", "C 'c'"]);
    assert_eq!(tokens_with(b"a]]>b", |t| t.set_state(State::CdataSection)), ["C 'ab'"]);
}

/// Every numeric reference from `&#x0;` to `&#x110000;` gives what the standard says (13.2.5.80): U+FFFD for 0, for a
/// surrogate and for a number past U+10FFFF; the Windows-1252 letter for 0x80 to 0x9F where there is one; else the
/// code point itself, in UTF-8 as Rust encodes it. (The html5lib tests have no code point from U+0800 to U+0FFF.)
#[test]
fn every_numeric_reference() {
    const C1: [u32; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039, 0x0152, 0x8D,
        0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC, 0x2122, 0x0161, 0x203A,
        0x0153, 0x9D, 0x017E, 0x0178,
    ];
    let mut input = String::new();
    let mut want = String::new();
    for code in 0..=0x110000u32 {
        input.push_str(&format!("&#x{code:X};"));
        let c = if code == 0 || (0xD800..=0xDFFF).contains(&code) || code > 0x10FFFF {
            0xFFFD
        } else if (0x80..=0x9F).contains(&code) {
            C1[(code - 0x80) as usize]
        } else {
            code
        };
        want.push(char::from_u32(c).unwrap());
    }
    let mut t = Tokenizer::new(input.as_bytes());
    let mut got = Vec::new();
    while let Some(token) = t.next_token() {
        match token {
            Token::Characters(c) => got.extend_from_slice(c),
            other => panic!("{other:?}"),
        }
    }
    assert!(got == want.as_bytes(), "the numeric references differ from the standard's");
    // And decimal: the same numbers.
    let dec: String = (0..=0x110000u32).map(|c| format!("&#{c};")).collect();
    let mut t = Tokenizer::new(dec.as_bytes());
    let mut got = Vec::new();
    while let Some(Token::Characters(c)) = t.next_token() {
        got.extend_from_slice(c);
    }
    assert!(got == want.as_bytes(), "the decimal references differ from the standard's");
}
