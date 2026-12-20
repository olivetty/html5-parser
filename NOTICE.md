# Notices

This repository's own code is under the MIT licence ([LICENSE](LICENSE)). What it was written from, and what it is
tested against, is listed here.

## The HTML Standard (WHATWG)

The tokenizer (`src/tokenizer.rt`) and the tree builder (`src/tree.rt`) are
written from the HTML Standard, sections 13.2 to 13.5 (<https://html.spec.whatwg.org/multipage/parsing.html>, read on
2026-12-19), and `src/html_tables.rt` and `src/tree_tables.rt` hold data taken from it, written by
`tools/html_tables.py` and `tools/tree_tables.py`: the 2,231 named character references of
<https://html.spec.whatwg.org/entities.json>, the names and categories of elements, the SVG name adjustments, the
DOCTYPEs of quirks mode and the numeric-reference replacement table. The standard is © WHATWG (Apple, Google, Mozilla,
Microsoft), under CC BY 4.0, and the portions of it in source code are under the BSD 3-Clause License. Both are in
[LICENSE-WHATWG](LICENSE-WHATWG). This is attribution, and the code is not endorsed by the WHATWG.

## Test data that is not in this repository

The tests that this repository's README measures run on files that the reader downloads; none of them is copied here.

* [html5lib-tests](https://github.com/html5lib/html5lib-tests) (MIT): the tokenizer tests (`tokenizer/*.test`),
  at commit `c5495c539ca8a79c3c5107f5f14010bcff9a35d5`.
* [web-platform-tests](https://github.com/web-platform-tests/wpt) (3-Clause BSD): the tree-construction tests
  (`html/syntax/parsing/resources/*.dat`), at commit `006badff15aa5eb4477e17d3d3f6dd2141ec5c25`. The format of the
  trees that `Document::dump` writes and that `tests/tree.rs` and the examples use is the one of these files.

## A reference that is not in this repository

[lexbor](https://github.com/lexbor/lexbor) (Apache-2.0), a C HTML5 parser, is the reference of
`tools/compare_lexbor.py`. `tools/lexbor_cmp.c` is this repository's own code that calls lexbor's public API; none of
lexbor's code is copied here, and lexbor is built by the reader.
