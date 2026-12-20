// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! Trees that were worked out by hand from the standard (13.2.6), and the walking API.

use html5_parser::{
    parse, parse_fragment, parse_with, AttributeNamespace, Context, Namespace, NodeKind, Options, QuirksMode,
};

/// Each case: the input, and the tree in the format of the tests of html5lib (the lines under `#document`).
const CASES: &[(&str, &str)] = &[
    ("", "| <html>\n|   <head>\n|   <body>\n"),
    ("Test", "| <html>\n|   <head>\n|   <body>\n|     \"Test\"\n"),
    (
        "<!DOCTYPE html><html><head></head><body></body></html>",
        "| <!DOCTYPE html>\n| <html>\n|   <head>\n|   <body>\n",
    ),
    // A start tag closes the open paragraph.
    (
        "<p>one<p>two",
        "| <html>\n|   <head>\n|   <body>\n|     <p>\n|       \"one\"\n|     <p>\n|       \"two\"\n",
    ),
    // The adoption agency: the misnested end tag `</b>` splits the `b` around the paragraph (13.2.6.4.7).
    (
        "<b><p>x</b>y</p>",
        "| <html>\n|   <head>\n|   <body>\n|     <b>\n|     <p>\n|       <b>\n|         \"x\"\n|       \"y\"\n",
    ),
    // Optional end tags of list items and of definitions.
    (
        "<ul><li>a<li>b</ul>",
        "| <html>\n|   <head>\n|   <body>\n|     <ul>\n|       <li>\n|         \"a\"\n|       <li>\n|         \"b\"\n",
    ),
    (
        "<dl><dt>a<dd>b<dt>c",
        "| <html>\n|   <head>\n|   <body>\n|     <dl>\n|       <dt>\n|         \"a\"\n|       <dd>\n|         \"b\"\n|       <dt>\n|         \"c\"\n",
    ),
    // A table gets its `tbody`; text after `</table>` is outside it.
    (
        "<table><tr><td>a</table>b",
        "| <html>\n|   <head>\n|   <body>\n|     <table>\n|       <tbody>\n|         <tr>\n|           <td>\n|             \"a\"\n|     \"b\"\n",
    ),
    // Foster parenting: text inside a table goes before it.
    (
        "<table>x<tr><td>y</table>",
        "| <html>\n|   <head>\n|   <body>\n|     \"x\"\n|     <table>\n|       <tbody>\n|         <tr>\n|           <td>\n|             \"y\"\n",
    ),
    // SVG keeps the case of `foreignObject`, whose children are HTML again; a self-closing tag closes in SVG.
    (
        "<svg><foreignObject><p>x</p></foreignObject><circle r=\"1\"/></svg>",
        "| <html>\n|   <head>\n|   <body>\n|     <svg svg>\n|       <svg foreignObject>\n|         <p>\n|           \"x\"\n|       <svg circle>\n|         r=\"1\"\n",
    ),
    // An HTML start tag breaks out of foreign content.
    (
        "<svg><p>x",
        "| <html>\n|   <head>\n|   <body>\n|     <svg svg>\n|     <p>\n|       \"x\"\n",
    ),
    // MathML's annotation-xml with an HTML encoding is an HTML integration point.
    (
        "<math><mi>x</mi><annotation-xml encoding=\"text/html\"><p>y</p></annotation-xml></math>",
        "| <html>\n|   <head>\n|   <body>\n|     <math math>\n|       <math mi>\n|         \"x\"\n|       <math annotation-xml>\n|         encoding=\"text/html\"\n|         <p>\n|           \"y\"\n",
    ),
    // A repeated attribute keeps its first value; attributes print sorted by name.
    (
        "<a z=1 href=2 href=3 b=4>",
        "| <html>\n|   <head>\n|   <body>\n|     <a>\n|       b=\"4\"\n|       href=\"2\"\n|       z=\"1\"\n",
    ),
    // Character references: with and without `;`, and a legacy name followed by letters.
    (
        "<p>&lt;&amp;&notit;&ampx; &#65;&#x42;",
        "| <html>\n|   <head>\n|   <body>\n|     <p>\n|       \"<&\u{ac}it;&x; AB\"\n",
    ),
    // In an attribute value a name without `;` followed by a letter, a digit or `=` is not a reference.
    (
        "<a title=\"&ampx &amp=\">",
        "| <html>\n|   <head>\n|   <body>\n|     <a>\n|       title=\"&ampx &amp=\"\n",
    ),
    // Comments, before and after the root element, and a DOCTYPE with identifiers.
    (
        "<!-- a --><!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://x/y.dtd\"><!--b-->",
        "| <!--  a  -->\n| <!DOCTYPE html \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"http://x/y.dtd\">\n| <!-- b -->\n| <html>\n|   <head>\n|   <body>\n",
    ),
    // A template's content is apart from its children, and a cell is fine there without a table.
    (
        "<template><tr><td>x</template>",
        "| <html>\n|   <head>\n|     <template>\n|       content\n|         <tr>\n|           <td>\n|             \"x\"\n|   <body>\n",
    ),
    // Text elements: RCDATA and RAWTEXT read markup as text; a `script` reads script data.
    (
        "<title>a<b>&amp;</title><style>a<b>&amp;</style>",
        "| <html>\n|   <head>\n|     <title>\n|       \"a<b>&\"\n|     <style>\n|       \"a<b>&amp;\"\n|   <body>\n",
    ),
    // The newline after `<pre>` is dropped, and the one after `<textarea>`.
    (
        "<pre>\nx</pre><textarea>\ny</textarea>",
        "| <html>\n|   <head>\n|   <body>\n|     <pre>\n|       \"x\"\n|     <textarea>\n|       \"y\"\n",
    ),
    // Content after `</body>` goes back into the body; a second `<body>` adds its attributes.
    (
        "<body a=1></body>x<body b=2>",
        "| <html>\n|   <head>\n|   <body>\n|     a=\"1\"\n|     b=\"2\"\n|     \"x\"\n",
    ),
    // A frameset document has no body.
    (
        "<frameset><frame></frameset>",
        "| <html>\n|   <head>\n|   <frameset>\n|     <frame>\n",
    ),
    // Void elements take no children, and a stray `</p>` makes a paragraph.
    (
        "<br/>x</p><img src=a>",
        "| <html>\n|   <head>\n|   <body>\n|     <br>\n|     \"x\"\n|     <p>\n|     <img>\n|       src=\"a\"\n",
    ),
];

#[test]
fn trees_worked_out_from_the_standard() {
    for (input, want) in CASES {
        let doc = parse(input.as_bytes());
        assert_eq!(doc.dump(), *want, "input {input:?}");
        assert!(!doc.is_fragment());
    }
}

#[test]
fn noscript_follows_the_scripting_flag() {
    let input = b"<noscript><p>x</p></noscript>";
    let off = parse(input).dump();
    assert_eq!(off, "| <html>\n|   <head>\n|     <noscript>\n|   <body>\n|     <p>\n|       \"x\"\n");
    let on = parse_with(input, &Options { scripting: true }).dump();
    assert_eq!(on, "| <html>\n|   <head>\n|     <noscript>\n|       \"<p>x</p>\"\n|   <body>\n");
}

#[test]
fn quirks_mode_comes_from_the_doctype() {
    let mode = |s: &str| parse(s.as_bytes()).quirks_mode();
    assert_eq!(mode("<!DOCTYPE html><p>"), QuirksMode::NoQuirks);
    assert_eq!(mode("<p>"), QuirksMode::Quirks);
    assert_eq!(mode("<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\"><p>"), QuirksMode::Quirks);
    assert_eq!(
        mode("<!DOCTYPE html PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\" \"http://www.w3.org/TR/html4/loose.dtd\">"),
        QuirksMode::LimitedQuirks
    );
    assert_eq!(
        mode("<!DOCTYPE html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"x\"><p>"),
        QuirksMode::LimitedQuirks
    );
    assert_eq!(mode("<!DOCTYPE html SYSTEM \"about:legacy-compat\"><p>"), QuirksMode::NoQuirks);
}

fn fragment(context: &str, namespace: Namespace, input: &str) -> String {
    let ctx = Context { name: context.as_bytes(), namespace };
    let doc = parse_fragment(input.as_bytes(), &ctx, &Options::default());
    assert!(doc.is_fragment());
    doc.dump()
}

#[test]
fn fragments_are_parsed_in_their_context() {
    // The rules of the context's insertion mode: a `tr` takes cells, a `table` gets its `tbody`.
    assert_eq!(fragment("tr", Namespace::Html, "<td>1<td>2"), "| <td>\n|   \"1\"\n| <td>\n|   \"2\"\n");
    assert_eq!(
        fragment("table", Namespace::Html, "<tr><td>x"),
        "| <tbody>\n|   <tr>\n|     <td>\n|       \"x\"\n"
    );
    assert_eq!(fragment("body", Namespace::Html, "<p>a<p>b"), "| <p>\n|   \"a\"\n| <p>\n|   \"b\"\n");
    // The tokenizer state of the context: RCDATA for `title`, script data for `script`.
    assert_eq!(fragment("title", Namespace::Html, "<b>x</b>"), "| \"<b>x</b>\"\n");
    assert_eq!(fragment("script", Namespace::Html, "<b>x</b>"), "| \"<b>x</b>\"\n");
    // Upper case in the context's name is folded; foreign contexts.
    assert_eq!(fragment("TITLE", Namespace::Html, "<b>"), "| \"<b>\"\n");
    assert_eq!(fragment("svg", Namespace::Svg, "<circle/>x"), "| <svg circle>\n| \"x\"\n");
    // A fragment's root is an element, below the document node.
    let ctx = Context { name: b"div", namespace: Namespace::Html };
    let doc = parse_fragment(b"a<b>c", &ctx, &Options::default());
    assert_eq!(doc.root().name(), b"html");
    assert_eq!(doc.root().parent().unwrap().kind(), NodeKind::Document);
    assert_eq!(doc.root().children().count(), 2);
}

#[test]
#[should_panic(expected = "needs a name")]
fn a_fragment_needs_a_context() {
    let ctx = Context { name: b"", namespace: Namespace::Html };
    let _ = parse_fragment(b"x", &ctx, &Options::default());
}

#[test]
fn walking_the_tree() {
    let doc = parse(b"<!DOCTYPE html><div id=a class='b c'><p>one<!--c--><br><span>two</span></div><i>x</i>");
    let root = doc.root();
    assert_eq!(root.kind(), NodeKind::Document);
    assert_eq!(root.parent(), None);
    let kinds: Vec<NodeKind> = root.children().map(|n| n.kind()).collect();
    assert_eq!(kinds, [NodeKind::Doctype, NodeKind::Element]);
    let doctype = root.first_child().unwrap();
    assert_eq!(doctype.name(), b"html");
    assert_eq!(doctype.public_id(), None);
    assert_eq!(doctype.system_id(), None);
    let html = root.last_child().unwrap();
    assert_eq!(html.name(), b"html");
    assert_eq!(html.namespace(), Some(Namespace::Html));
    assert_eq!(html.previous_sibling(), Some(doctype));
    assert_eq!(html.next_sibling(), None);
    let body = html.last_child().unwrap();
    let div = body.first_child().unwrap();
    assert_eq!(div.parent(), Some(body));
    assert_eq!(div.attribute(b"id"), Some(&b"a"[..]));
    assert_eq!(div.attribute(b"CLASS"), Some(&b"b c"[..]));
    assert_eq!(div.attribute(b"style"), None);
    let attrs: Vec<(&[u8], &[u8])> = div.attributes().map(|a| (a.name, a.value)).collect();
    assert_eq!(attrs, [(&b"id"[..], &b"a"[..]), (&b"class"[..], &b"b c"[..])]);
    assert!(div.attributes().all(|a| a.namespace == AttributeNamespace::None));
    // Document order, and the element's own text through its children.
    let names: Vec<String> = div
        .descendants()
        .map(|n| match n.kind() {
            NodeKind::Element => String::from_utf8_lossy(n.name()).into_owned(),
            NodeKind::Text => format!("{:?}", String::from_utf8_lossy(n.data())),
            NodeKind::Comment => format!("<!--{}-->", String::from_utf8_lossy(n.data())),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(names, ["p", "\"one\"", "<!--c-->", "br", "span", "\"two\""]);
    // The whole document, from the root: 1 doctype, html, head, body, div, p, "one", comment, br, span, "two", i, "x".
    assert_eq!(root.descendants().count(), 13);
    assert_eq!(doc.node_count(), 14); // and the document node itself
    // Handles come back to the same node; a handle that is not the document's is refused.
    assert_eq!(doc.node(div.id()), Some(div));
    assert!(doc.node(parse(b"").root().id()).is_some());
    let big = parse(&b"<i>".repeat(100));
    let last = big.root().descendants().last().unwrap().id();
    assert!(doc.node(last).is_none());
    // Text and names that are not elements' answer with nothing, not with a panic.
    assert_eq!(div.data(), b"");
    assert_eq!(div.first_child().unwrap().first_child().unwrap().name(), b"");
    assert_eq!(div.template_contents(), None);
}

#[test]
fn namespaced_attributes_and_foreign_names() {
    let doc = parse(b"<svg viewBox='0 0 1 1' xlink:href=u xml:lang=en xmlns:xlink=x><linearGradient/></svg>");
    let svg = doc.root().last_child().unwrap().last_child().unwrap().first_child().unwrap();
    assert_eq!((svg.name(), svg.namespace()), (&b"svg"[..], Some(Namespace::Svg)));
    let attrs: Vec<(AttributeNamespace, &[u8], &[u8])> = svg.attributes().map(|a| (a.namespace, a.name, a.value)).collect();
    assert_eq!(
        attrs,
        [
            (AttributeNamespace::None, &b"viewBox"[..], &b"0 0 1 1"[..]),
            (AttributeNamespace::XLink, &b"href"[..], &b"u"[..]),
            (AttributeNamespace::Xml, &b"lang"[..], &b"en"[..]),
            (AttributeNamespace::Xmlns, &b"xlink"[..], &b"x"[..]),
        ]
    );
    // `attribute` looks only among those with no namespace, and without regard to case.
    assert_eq!(svg.attribute(b"viewbox"), Some(&b"0 0 1 1"[..]));
    assert_eq!(svg.attribute(b"href"), None);
    assert_eq!(svg.first_child().unwrap().name(), b"linearGradient");
}

#[test]
fn template_contents_are_apart() {
    let doc = parse(b"<template><p>a</p></template>");
    let template = doc.root().first_child().unwrap().first_child().unwrap().first_child().unwrap();
    assert_eq!(template.name(), b"template");
    assert_eq!(template.first_child(), None);
    let contents = template.template_contents().unwrap();
    assert_eq!(contents.kind(), NodeKind::TemplateContents);
    assert_eq!(contents.first_child().unwrap().name(), b"p");
    assert_eq!(contents.parent(), None);
    // The walk from the document does not enter it.
    assert!(doc.root().descendants().all(|n| n.name() != b"p"));
    assert!(contents.descendants().any(|n| n.name() == b"p"));
}

#[test]
fn processing_instruction_and_doctype_nodes() {
    let doc = parse(b"<!DOCTYPE html PUBLIC 'p' 's'><?target some data><p>");
    let kinds: Vec<NodeKind> = doc.root().children().map(|n| n.kind()).collect();
    assert_eq!(kinds, [NodeKind::Doctype, NodeKind::ProcessingInstruction, NodeKind::Element]);
    let doctype = doc.root().first_child().unwrap();
    assert_eq!(doctype.public_id(), Some(&b"p"[..]));
    assert_eq!(doctype.system_id(), Some(&b"s"[..]));
    let pi = doctype.next_sibling().unwrap();
    assert_eq!((pi.name(), pi.data()), (&b"target"[..], &b"some data"[..]));
}

#[test]
fn newlines_are_normalized_and_other_bytes_pass_through() {
    let doc = parse(b"a\r\nb\rc");
    assert_eq!(doc.dump(), "| <html>\n|   <head>\n|   <body>\n|     \"a\nb\nc\"\n");
    // Input that is not UTF-8 is not replaced: the bytes are in the tree as they came.
    let doc = parse(b"x\xffy\xc3");
    let text = doc.root().last_child().unwrap().last_child().unwrap().first_child().unwrap();
    assert_eq!(text.data(), b"x\xffy\xc3");
    // A NUL in text is dropped in the body; and in a comment it is U+FFFD.
    assert_eq!(parse(b"a\0b").dump(), "| <html>\n|   <head>\n|   <body>\n|     \"ab\"\n");
    assert_eq!(parse(b"<!--a\0b-->").dump(), "| <!-- a\u{fffd}b -->\n| <html>\n|   <head>\n|   <body>\n");
}

#[test]
fn an_input_with_cr_gives_the_tree_of_the_same_input_with_lf() {
    // Input with a CR is copied with its newlines normalized, and input without one is read where it is: the two
    // paths must give one tree. Each case here has an LF written as LF, as CR LF and as CR.
    let mut inputs: Vec<String> = CASES.iter().map(|(input, _)| input.to_string()).collect();
    inputs.push("<pre>\n\nx\ny</pre><textarea>\na\n</textarea><!--\nc\n--><p title=\"a\nb\">t\n".to_string());
    inputs.push("<table>\n<tr>\n<td>a\n<b>\nb</td>\n</table>\n<svg>\n<g>\n</svg>".to_string());
    for input in inputs {
        let lf = parse(input.as_bytes()).dump();
        assert_eq!(parse(input.replace('\n', "\r\n").as_bytes()).dump(), lf, "CR LF in {input:?}");
        assert_eq!(parse(input.replace('\n', "\r").as_bytes()).dump(), lf, "CR in {input:?}");
        assert_eq!(
            fragment("div", Namespace::Html, &input.replace('\n', "\r\n")),
            fragment("div", Namespace::Html, &input),
            "fragment, {input:?}"
        );
    }
}
