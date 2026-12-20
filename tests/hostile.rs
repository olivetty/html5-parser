// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Hostile inputs: nesting a million deep, attributes and values of many megabytes, the adoption agency's worst
//! cases, every short input over a set of significant bytes, and random markup with a fixed seed. Each parse must
//! end, must not panic, and must give a tree that holds together ([`check_tree`]).
//!
//! The sizes are those that a debug build (with overflow checks) also finishes in a few seconds. The time of the
//! shapes that grow with the square of the nesting (`div` inside `div`, see the README) is not asserted here;
//! `tools/scaling.py` measures it.

use html5_parser::{parse, parse_fragment, Context, Document, Namespace, Options, Token, Tokenizer};

#[path = "common/check.rs"]
mod check;
use check::check_tree;

fn depth_of_last(doc: &Document) -> usize {
    let mut node = doc.root();
    while let Some(last) = node.last_child() {
        node = last;
    }
    let mut depth = 0;
    while let Some(p) = node.parent() {
        node = p;
        depth += 1;
    }
    depth
}

#[test]
fn nesting_a_million_deep_does_not_recurse() {
    // A thread with a small stack: nothing in parsing, walking, or dropping recurses with the depth.
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut input = b"<span>".repeat(1_000_000);
            input.extend_from_slice(b"x");
            let doc = parse(&input);
            // html, body, 1,000,000 spans and the text; the head is a sibling of the body.
            assert_eq!(depth_of_last(&doc), 1_000_000 + 2 + 1);
            assert_eq!(doc.root().descendants().count(), 1_000_000 + 4);
            assert_eq!(check_tree(&doc), 1_000_000 + 5);
            drop(doc);
            // The same, closed again with end tags, and with other kinds of element.
            for (open, close) in [("<i>", "</i>"), ("<svg><g>", "</g></svg>"), ("<template>", "</template>")] {
                let n = 100_000;
                let doc = parse(format!("{}x{}", open.repeat(n), close.repeat(n)).as_bytes());
                check_tree(&doc);
            }
        })
        .unwrap();
    handle.join().expect("a parse on a 256 KiB stack");
}

#[test]
fn dump_of_a_deep_tree_uses_no_recursion() {
    let handle = std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let n = 2_000;
            let doc = parse(format!("{}x", "<span>".repeat(n)).as_bytes());
            let dump = doc.dump();
            assert_eq!(dump.lines().count(), 3 + n + 1);
            assert!(dump.ends_with("\"x\"\n"));
        })
        .unwrap();
    handle.join().unwrap();
}

#[test]
fn nesting_whose_time_grows_with_the_square_is_still_right() {
    // `div`, `ul` and `li` each look through the stack of open elements for a `p` (13.2.6.4.7): the time of these
    // grows with the square of the depth, so the depth here is small.
    for (open, name) in [("<div>", "div"), ("<ul><li>", "li"), ("<center>", "center"), ("<div><p>", "p")] {
        let n = 1_500;
        let doc = parse(open.repeat(n).as_bytes());
        check_tree(&doc);
        let mut count = 0;
        let mut node = doc.root().last_child().unwrap().last_child().unwrap(); // the body
        while let Some(c) = node.first_child() {
            node = c;
            if node.name() == name.as_bytes() {
                count += 1;
            }
        }
        // `p` is closed by the next `div`, so nests only once per pair of tags: they are siblings, not nested.
        assert!(count >= 1);
    }
}

#[test]
fn huge_attributes() {
    // One value of 20 MB, a million repeats of one name (each dropped at once), and 4,000 different names.
    let mut input = b"<a href=\"".to_vec();
    input.extend(std::iter::repeat_n(b'v', 20_000_000));
    input.extend_from_slice(b"\">");
    let doc = parse(&input);
    let a = doc.root().last_child().unwrap().last_child().unwrap().first_child().unwrap();
    assert_eq!(a.attribute(b"href").unwrap().len(), 20_000_000);
    check_tree(&doc);

    let mut input = b"<a".to_vec();
    for _ in 0..1_000_000 {
        input.extend_from_slice(b" x=1");
    }
    let doc = parse(&input);
    assert_eq!(doc.root().descendants().count(), 3); // html, head and body: the tag has no `>`, so there is no `a`
    input.extend_from_slice(b">");
    let doc = parse(&input);
    let a = doc.root().last_child().unwrap().last_child().unwrap().first_child().unwrap();
    assert_eq!(a.attributes().count(), 1);

    let mut input = b"<a".to_vec();
    for i in 0..4_000 {
        input.extend_from_slice(format!(" n{i}={i}").as_bytes());
    }
    input.extend_from_slice(b">");
    let doc = parse(&input);
    let a = doc.root().last_child().unwrap().last_child().unwrap().first_child().unwrap();
    assert_eq!(a.attributes().count(), 4_000);
    assert_eq!(a.attribute(b"n3999"), Some(&b"3999"[..]));
}

#[test]
fn the_adoption_agencys_worst_cases() {
    // Each shape misnests formatting elements so that `</b>` and `</a>` run the adoption agency's loops to their
    // bounds, over a list of active formatting elements as long as the standard allows. Nothing may blow up: the
    // number of nodes stays within a small multiple of the number of tags.
    let n = 3_000;
    let shapes: Vec<(&str, String)> = vec![
        ("<b><i> then </b></i>", format!("<p>{}{}", "<b><i>".repeat(n), "</b></i>".repeat(n))),
        ("<a><p>x</a> pairs", "<a><p>x</a>".repeat(n)),
        ("<b id=N> all different", (0..n).map(|i| format!("<b id={i}>")).collect::<String>() + &"</b>".repeat(n)),
        ("<b><p> then </b>", format!("{}{}", "<b><p>".repeat(n), "</b>".repeat(n))),
        ("<a><table><a>", format!("{}x{}", "<a><table><a>".repeat(n), "</a></table></a>".repeat(n))),
        ("<b><table><b>", "<b><table><tr><td><b>".repeat(n)),
        ("<font><div> then </font>", format!("{}{}", "<font><div>".repeat(n), "</font>".repeat(n))),
        ("<b><div><b> then </b>", format!("{}{}", "<b><div><b>".repeat(n), "</b>".repeat(n))),
        ("<nobr> in <nobr>", "<nobr>x".repeat(n)),
        ("</b> with nothing open", "</b>".repeat(n * 10)),
        ("table in b in table", "<table><b><table><b>".repeat(n)),
    ];
    for (name, input) in &shapes {
        let doc = parse(input.as_bytes());
        let reached = check_tree(&doc);
        let tags = input.matches('<').count();
        assert!(reached <= 12 * tags + 16, "{name}: {reached} nodes from {tags} tags");
    }
}

#[test]
fn deep_and_wide_documents() {
    // A million siblings, and a million elements with text: the arena grows, nothing is quadratic.
    let doc = parse(&b"<p>x".repeat(1_000_000));
    assert_eq!(doc.root().last_child().unwrap().last_child().unwrap().children().count(), 1_000_000);
    assert_eq!(check_tree(&doc), 2_000_000 + 4);
    let doc = parse(&b"<br>".repeat(1_000_000));
    assert_eq!(check_tree(&doc), 1_000_000 + 4);
}

#[test]
fn the_tokenizer_on_huge_tokens() {
    let count = |input: &[u8]| {
        let mut t = Tokenizer::new(input);
        let mut n = 0;
        let mut bytes = 0;
        while let Some(token) = t.next_token() {
            n += 1;
            if let Token::Characters(c) | Token::Comment(c) = token {
                bytes += c.len();
            }
        }
        (n, bytes)
    };
    let mut comment = b"<!--".to_vec();
    comment.extend(std::iter::repeat_n(b'-', 10_000_000));
    // After `<!--` the first two dashes are the start and the end of a comment that never ends; the others are data.
    assert_eq!(count(&comment), (1, 10_000_000 - 2));
    assert_eq!(count(&b"&".repeat(5_000_000)), (1, 5_000_000));
    let mut digits = b"&#".to_vec();
    digits.extend(std::iter::repeat_n(b'9', 5_000_000));
    assert_eq!(count(&digits), (1, 3)); // far past U+10FFFF: one U+FFFD, in 3 bytes of UTF-8
    let mut name = b"&".to_vec();
    name.extend(std::iter::repeat_n(b'a', 5_000_000));
    assert_eq!(count(&name), (1, 5_000_001));
    assert_eq!(count(&b"<".repeat(5_000_000)), (1, 5_000_000));
    // `</` and then `<`, which cannot start an end tag: a bogus comment, from the second `<` to the end of the input.
    assert_eq!(count(&b"</".repeat(1_000_000)), (1, 2_000_000 - 2));
}

/// Every input of up to three bytes over 23 of the bytes that steer the tokenizer, as a document and as fragments.
#[test]
fn every_short_input() {
    let alphabet: &[u8] = b"<>/!-?&#;[]=\"' \n\r\0xAp0\xff";
    let contexts: [(&[u8], Namespace); 6] = [
        (b"div", Namespace::Html),
        (b"tr", Namespace::Html),
        (b"select", Namespace::Html),
        (b"title", Namespace::Html),
        (b"svg", Namespace::Svg),
        (b"mi", Namespace::MathMl),
    ];
    let mut inputs: Vec<Vec<u8>> = vec![Vec::new()];
    let mut layer: Vec<Vec<u8>> = vec![Vec::new()];
    for _ in 0..3 {
        let mut next = Vec::new();
        for base in &layer {
            for &b in alphabet {
                let mut s = base.clone();
                s.push(b);
                next.push(s);
            }
        }
        inputs.extend(next.iter().cloned());
        layer = next;
    }
    let k = alphabet.len();
    assert_eq!(inputs.len(), 1 + k + k * k + k * k * k);
    for input in &inputs {
        let doc = parse(input);
        check_tree(&doc);
        let mut t = Tokenizer::new(input);
        let mut n = 0;
        while t.next_token().is_some() {
            n += 1;
            assert!(n <= 2 * input.len() + 2);
        }
        for (name, namespace) in contexts {
            let doc = parse_fragment(input, &Context { name, namespace }, &Options::default());
            check_tree(&doc);
        }
    }
}

/// Random markup built from pieces of the standard's grammar, with a fixed seed: documents with scripting off and on,
/// and fragments of 12 contexts. Parsing twice gives the same tree.
#[test]
fn random_markup() {
    let pieces: &[&str] = &[
        "<html>", "</html>", "<head>", "</head>", "<body>", "</body>", "<p>", "</p>", "<div>", "</div>", "<span>",
        "</span>", "<b>", "</b>", "<i>", "</i>", "<a href=x>", "</a>", "<table>", "</table>", "<tr>", "</tr>", "<td>",
        "</td>", "<th>", "<tbody>", "<caption>", "<colgroup>", "<col>", "<select>", "<option>", "</select>",
        "<optgroup>", "<template>", "</template>", "<svg>", "</svg>", "<math>", "</math>", "<foreignObject>",
        "<desc>", "<mi>", "<annotation-xml encoding=text/html>", "<title>", "</title>", "<style>", "</style>",
        "<script>", "</script>", "<textarea>", "</textarea>", "<noscript>", "</noscript>", "<frameset>", "<frame>",
        "</frameset>", "<form>", "</form>", "<li>", "<ul>", "</ul>", "<dd>", "<dt>", "<h1>", "<h2>", "</h3>",
        "<br>", "<hr>", "<img src=a>", "<input>", "<button>", "<nobr>", "<font>", "<plaintext>", "<xmp>",
        "<iframe>", "<ruby>", "<rt>", "<rp>", "<!-- c -->", "<!--", "-->", "<!DOCTYPE html>", "<!DOCTYPE>",
        "<![CDATA[", "]]>", "<?pi x>", "&amp;", "&lt", "&#0;", "&#x80;", "&notit;", "text", " ", "\n", "\r\n", "\0",
        "<", ">", "/", "=", "\"", "'", "<a x=1 x=2>", "</p x=1>", "<br/>", "<b/>", "</", "<!", "&",
    ];
    let contexts: [(&[u8], Namespace); 12] = [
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
    let mut state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next = move || {
        // xorshift64*
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33
    };
    for round in 0..6_000 {
        let mut input = String::new();
        for _ in 0..(next() % 40) {
            input.push_str(pieces[(next() % pieces.len() as u64) as usize]);
        }
        let options = Options { scripting: round % 3 == 0 };
        let doc = html5_parser::parse_with(input.as_bytes(), &options);
        check_tree(&doc);
        assert_eq!(doc.dump(), html5_parser::parse_with(input.as_bytes(), &options).dump(), "{input:?}");
        let (name, namespace) = contexts[round % contexts.len()];
        let doc = parse_fragment(input.as_bytes(), &Context { name, namespace }, &options);
        check_tree(&doc);
    }
}
