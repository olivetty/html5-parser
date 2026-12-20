# html5-parser: an HTML5 tokenizer and tree builder, built with Rattle

An HTML5 parser in about 5,200 lines of plain Rattle, plus 1,350 lines of tables generated from the standard: the
tokenizer of the WHATWG HTML Standard (84 numbered states, the 2,231 named character references) and its tree
construction (21 insertion modes, the adoption agency algorithm, foster parenting, SVG and MathML, templates,
fragments). **It passes all 7,046 html5lib tokenizer tests and 1,967 of the 1,973 tree-construction tests of
web-platform-tests** (the other six run a script, and scripting is off). **It builds, line for line, the same tree as
lexbor, a C parser, on 9 saved web pages and on 5 generated documents of 5.9 to 26 MB, and reads the same tags on the 9
pages.** Two fuzzing runs of each target under AddressSanitizer (27.3 million tokenizer inputs and 6.0 million tree inputs in all) found nothing. On one
core, the proved build's whole parser runs at 0.55 to 1.51 times the speed of lexbor's on the 9 pages and at 0.14 to 1.43
on the 5 generated documents, and its tokenizer at 0.95 to 2.36 and 0.71 to 1.64 (see "Measured": lexbor is faster on
text-heavy input). There is no `unsafe` and there are no dependencies. Rattle's compiler proves, for every input and in
the build, that the tokenizer and the tree builder (the `.rt` files) never abort (no index out of range, no integer
overflow) and always end, and that the `.rs` files around them are memory safe.

```rust
let doc = html5_parser::parse(b"<p>Hello <b>big<p>world");
let body = doc.root().last_child().unwrap().last_child().unwrap(); // html, then body
assert_eq!(body.children().map(|p| p.name()).collect::<Vec<_>>(), [b"p", b"p"]);
assert_eq!(
    doc.dump(),
    "| <html>\n|   <head>\n|   <body>\n|     <p>\n|       \"Hello \"\n|       <b>\n|         \"big\"\n\
     |     <p>\n|       <b>\n|         \"world\"\n"
);
```

## Measured

Machine: Intel Core Ultra 7 270K Plus, 24 cores, Ubuntu, Linux 7.0. Each row has a log
that the author keeps (the logs are not in this repository), with the command and the date; "Reproduce each measurement" below repeats the runs.
"Earlier" marks a number that was measured in the project this code was taken from and not run again here.

| What | Against | How many | Result | Log |
|---|---|---|---|---|
| Tokenizer tests | html5lib-tests `c5495c5`, one run per initial state | 7,046 runs | 7,046 pass | `html5-parser-html5lib.log` |
| Tree-construction tests | web-platform-tests `006badf`, `html/syntax/parsing` | 1,973 cases | 1,967 pass; the 6 others are `scripted_*` cases whose `<script>` changes the document | `html5-parser-wpt.log` |
| Trees | lexbor `25369c8` (C), line for line | 9 saved pages (not in this repository); 5 generated documents, 5.9 to 26 MB (SHA-256 of each dump) | all 14 the same | `html5-parser-lexbor-same.log`, `html5-parser-lexbor-same-synth.log` |
| Tags | lexbor's tokenizer | the same 9 pages, 46,140 tags | the same tags in the same order | `html5-parser-lexbor-same.log` |
| Fuzzing | libFuzzer with AddressSanitizer: a run of 10 minutes (`taskset -c 22`), then a run of 7 minutes on the final sources (cores 20 and 19, 4 GiB RSS limit) | tokenizer 13,482,762 + 13,848,258 inputs; tree 3,848,264 + 2,173,255 inputs | no crash, no hang, no broken tree: 0 artifacts in each run | `html5-parser-fuzz-tokenizer.log`, `-tree.log`, `html5-parser-fuzz-tokenizer-2.log`, `-tree-2.log` |
| Rattle build | `bazel build //:html5_parser //bench:bench`, proofs in `proofs/` | cold build, 1 | 91 s wall, 81 actions after `bazel clean --expunge`; `html5_parser.theorem` and `bench.theorem` made, no `.unproved` | `html5-parser-rattle-cold-2.log` |
| Planted bugs | Rattle's build, one bug at a time | 12 bugs, each put in `tokenizer.rt` or `tree.rt` and then taken out | 10 refused by the build (an index past the end, an overflow, a loop that does not end), each naming the goal that failed; 2 accepted (they give a wrong answer and do not abort): one fails 88 web-platform-tests cases, the other fails one test of `tests/tokens.rs` and no suite case. All 12 put back; the build passes again | `html5-parser-planted-3.log` (bugs 1 to 4), `html5-parser-planted-4.log` (5 to 12), `html5-parser-rattle-restored.log` |
| Speed | lexbor: tokenizer alone, and whole parser | 5 generated documents, 9 saved pages; median of 7 runs | below | `html5-parser-speed.log` |
| Hostile shapes | the time at 5,000 to 40,000 pieces | 13 shapes | nested `div`, nested `ul`/`li`, `div`/`p` pairs, and one tag with N attributes of different names: the time grows by 4 at each doubling (nested `ul`/`li`: 0.21 s at 5,000, 12.0 s at 40,000); the 9 other shapes: by 2 or less | `html5-parser-scaling.log`, `html5-parser-scaling-2.log` |
| Earlier, not run again here | 3.1 million tokenizer and 6.6 million tree inputs fuzzed | | no finding | the project this code was taken from |

### Speed

One core (`taskset -c 22`, an E-core of this CPU), the three programs interleaved, 7 runs each. A run reads the file
into memory, does one round that is not timed, and then 10 timed rounds (100 for the pages); its speed is the median of
its rounds, and the figure is the median of the 7 runs, in MB/s (10^6 bytes of input a second). lexbor is built from its
source at commit `25369c8` as a static library, Release, `-O3`. The tokenizer figures count every token but characters;
the parser figures include building the tree and freeing it. `cargo` is `examples/bench` built by `cargo build
--release` (the default profile); `rattle` is the same file built by Rattle, proved, with `o3 = True`
(`bench/BUILD.bazel`). The load average was 5 when the runs began and 4 to 5 after them
(`html5-parser-speed.log`); other work was running on the machine.

The 5 generated documents (`tools/gen_docs.py`, fixed seed), whole parser, then tokenizer alone:

| Document | Size | lexbor parse | cargo | rattle | lexbor tokenize | cargo | rattle |
|---|---|---|---|---|---|---|---|
| `elements`: 1,000,000 elements | 26.3 MB | 210.2 | 119.1 (0.57) | 135.9 (0.65) | 410.1 | 449.6 (1.10) | 499.0 (1.22) |
| `text`: paragraphs of text and references | 20.0 MB | 1461.3 | 141.4 (0.10) | 202.9 (0.14) | 1781.3 | 933.0 (0.52) | 1268.5 (0.71) |
| `tags`: dense small inline elements | 20.0 MB | 147.2 | 119.2 (0.81) | 140.7 (0.96) | 264.6 | 403.8 (1.53) | 435.1 (1.64) |
| `table`: 100,000 rows of 6 cells | 12.8 MB | 205.7 | 114.5 (0.56) | 124.4 (0.60) | 400.4 | 497.9 (1.24) | 584.7 (1.46) |
| `inline`: misnested formatting in cells | 5.9 MB | 63.9 | 85.5 (1.34) | 91.1 (1.43) | 260.6 | 349.7 (1.34) | 379.5 (1.46) |

(In brackets: the figure over lexbor's.) On the 9 saved pages, the ratios of the medians over lexbor's, from the
least to the greatest of the 9:

| 9 saved pages (0.6 KB to 1.8 MB) | cargo / lexbor | rattle / lexbor |
|---|---|---|
| whole parser | 0.41 to 1.17 | 0.55 to 1.51 |
| tokenizer alone | 0.78 to 1.75 | 0.95 to 2.36 |

On `text` the tokenizer alone runs at 0.52 to 0.71 of lexbor's speed and the whole parser at 0.10 to 0.14, so most of
the loss is after the tokenizer, in the tree builder's handling of a long run of text; it was not profiled further. The
Rattle build was faster than the cargo build in both modes on every generated document and every page. The two use
different compilers and settings (cargo's default release profile; Rattle's `o3`).

### Memory

Peak resident memory of one process that parses one generated document (`ru_maxrss`, one timed round after one that is not
timed, median of 5 runs; log `html5-parser-memory-1.txt`, kept by the author): the cargo release build of
`examples/bench parse`, and lexbor's parser through `tools/lexbor_cmp.c` (lexbor commit `25369c8`, Release -O3). Both read
the file into memory first.

| Document | File | this crate | lexbor | ratio |
|---|---|---|---|---|
| elements | 26.3 MB | 159.9 MB | 375.1 MB | 0.43 |
| tags | 20.0 MB | 197.9 MB | 486.3 MB | 0.41 |
| table | 12.8 MB | 106.6 MB | 220.5 MB | 0.48 |
| inline | 5.9 MB | 68.9 MB | 168.8 MB | 0.41 |
| text | 20.0 MB | 52.9 MB | 50.4 MB | 1.05 |

On the four documents of markup the tree used 0.41 to 0.48 of lexbor's memory; on the one that is mostly text, 1.05. A node
takes 64 bytes and an attribute 20 (read from the code). The Rattle build was not measured for memory.

## Use

`parse(bytes)` and `parse_with(bytes, &Options)` give a `Document` for a whole page, and `parse_fragment(bytes,
&Context, &Options)` one for the content of a given element, as `innerHTML` does. The `Document` is an arena:
`doc.root()` is a `Node` handle with `kind()`, `name()`, `namespace()`, `data()` (text, comment and
processing-instruction data), `attributes()` and `attribute(name)`, `template_contents()`, `parent()`, `first_child()`,
`last_child()`, `next_sibling()`, `previous_sibling()`, `children()` and `descendants()`; and `doc.quirks_mode()`,
`doc.node_count()` and `doc.dump()` (the text format of the tree tests of html5lib and web-platform-tests). Names, text
and values are byte slices of UTF-8 text: bytes that are not valid UTF-8 pass through, not replaced. Walking, dumping and
dropping a tree use no recursion, so a tree a million levels deep is walked on a small stack (`tests/hostile.rs`).

`Tokenizer::new(bytes)` is a lending iterator over `Token`s (characters, start tags with their attributes, end tags,
comments, DOCTYPEs, processing instructions) with no tree. A standalone tokenizer starts in the state that
`set_state` gives it, as html5lib's tokenizer tests do.

```rust
use html5_parser::{Token, Tokenizer};
let mut tokens = Tokenizer::new(b"<a href='/x'>one &amp; two</a>");
let mut text = Vec::new();
while let Some(token) = tokens.next_token() {
    match token {
        Token::StartTag { name, mut attributes, .. } => {
            assert_eq!(name, b"a");
            assert_eq!(attributes.next().unwrap().value, b"/x");
        }
        Token::Characters(bytes) => text.extend_from_slice(bytes),
        _ => {}
    }
}
assert_eq!(text, b"one & two");
```

Examples: `cargo run --release --example dump < page.html` prints the tree (options `--scripting` and `--fragment td`),
`--example tokens` prints the tokens, and `--example bench -- parse FILE` times the parser.

## Build and test

```bash
cargo +nightly-2026-08-15 test --release
cargo +nightly-2026-08-15 test                  # debug: overflow checks on
cargo +nightly-2026-08-15 build --release --all-targets
```

Cargo does not need Rattle: `build.rs` writes the four `.rt` files without the lines that only Rattle reads (`#[total]`,
`requires`, `ensures`) to `OUT_DIR`, and `src/lib.rs` includes them. The snippets of this README are compiled and run
as tests (`cargo test --doc`).

With Rattle: clone [Rattle](https://github.com/anthropics/rattle), put this line in `user.bazelrc` (not in git) and
run `bazel build //:html5_parser`. The build ends with `bazel-bin/html5_parser.theorem` and no `.unproved` file when
every proof goal is closed.

```text
common --override_module=rattle=/path/to/rattle/rattle
```

The proved files, `src/tokenizer.rt` (1,688 lines) and `src/tree.rt` (3,505 lines), are not split into smaller ones:
the contracts and the loop invariants of each function sit by name in `proofs/Invariants.antt`, and a proved file is
split only together with its proofs.

## Reproduce each measurement

Test data goes in your own empty folders. None of it is part of this repository.

* **html5lib tokenizer tests**: clone [html5lib-tests](https://github.com/html5lib/html5lib-tests) (commit `c5495c5`),
  `cargo build --release --examples`, then `python3 -I tools/html5lib.py html5lib-tests/tokenizer out/tok`.
* **web-platform-tests**: a sparse clone of [wpt](https://github.com/web-platform-tests/wpt) with `html/syntax/parsing`
  (commit `006badf`), then `python3 -I tools/wpt_tree.py wpt/html/syntax/parsing/resources out/wpt`. Both tools run
  `target/release/examples/{tokens,dump}`, or the program in the environment variable `BIN`.
* **lexbor**: build lexbor (commit `25369c8`) as a static library, Release (`cmake -DCMAKE_BUILD_TYPE=Release
  -DLEXBOR_BUILD_STATIC=ON -DLEXBOR_BUILD_SHARED=OFF`), compile `tools/lexbor_cmp.c` as its header says, then
  `python3 -I tools/compare_lexbor.py trees|tags|speed --lexbor lexbor_cmp ...` (its docstring lists the options). The
  generated documents: `python3 -I tools/gen_docs.py elements 1000000 elements.html`, and `text 20000000`,
  `tags 20000000`, `table 100000`, `inline 100000` (a fixed seed: the same bytes every time).
* **Speed of the Rattle build**: `bazel build //bench:bench`, and give `bazel-bin/bench/bench` to `compare_lexbor.py
  speed` as `--ours rattle=...`.
* **Fuzzing**: `cd fuzz && cargo +nightly-2026-08-15 fuzz run tokenizer corpus -- -max_total_time=600`, and `tree`;
  `python3 -I tools/seed_corpus.py WPT_DIR TOKENIZER_DIR OUT` makes the seeds from the two suites.
* **Planted bugs**: in a copy of this repository with a `user.bazelrc`, `python3 -I tools/plant_bugs.py COPY --tests
  WPT_DIR TOKENIZER_DIR`.
* **Growth of the time**: `python3 -I tools/scaling.py target/release/examples/bench --core 22`.

Every tool that runs a program under test gives it no core dump and at most 8 GiB of address space, and none of them
reads an output whole.

## Built with Rattle

[Rattle](https://github.com/anthropics/rattle) is a Rust dialect whose compiler proves programs in the build. Here
the tokenizer and the tree builder are 171 `#[total]` functions (46 and 125) with their `requires` and `ensures` lines in
the `.rt` files and the invariants and measures of their loops in `proofs/Invariants.antt` (450 lines). `bazel build
//:html5_parser` closes every goal, from a clean cache in 91 s on this machine, with no `proved = False`, no
`--unproved` and no `axioms`.

What the proof says is that the `.rt` code never aborts and always ends, whatever the input. It does not say that the
tree is the standard's tree: the suites above say that, for the inputs they hold, and two of the planted bugs (a name
that is looked up wrongly, a UTF-8 length boundary moved) are ones that the proof accepts, and that a suite or a test
refuses. The
`.rs` files (`src/document.rs`, `src/tokens.rs`, `src/dump.rs`) are proved memory safe, and each `+`, index and cast in
them keeps a check that stops the program instead of wrapping. The checks in the proved functions are branches that the
CPU predicts, so a proof removes instructions but changes the speed little: the speed of this parser comes from its
algorithm and its compiler's code generation, not from the proof.

## Limits

* **Scripting is off.** No script runs, and `Options::scripting` decides how `noscript` is parsed, and nothing else. The 6 failing
  tree-construction tests are the ones that need a script. The parts of the standard for custom elements, the
  sanitizer, declarative shadow roots and content patching are not implemented.
* **Some shapes take time that grows with the square of the input.** Nested `div`, nested `ul` and `li`, `div` and `p` pairs, and one tag with many attributes of different names take 4 times as long
  at each doubling of the size: 57 ms, 208 ms, 760 ms, 3.0 s for `div` nested 5,000, 10,000, 20,000 and 40,000 deep, 208 ms
  to 12.0 s for `ul` and `li`, and 16 ms to 935 ms for 5,000 to 40,000 attribute names (`tools/scaling.py`, one parse,
  process start included). Nested `span`, `b`, `table`, `svg` and `g`, `p`, misnested `b` and `i`, `a` and `p`, and a long
  attribute value or comment grow in a line (the time doubles with the size). The cause of the square was not profiled:
  the shapes that have it are the ones where a start tag looks through the stack of open elements, and a stack of
  thousands of open elements makes that long. There is no limit on depth; memory
  is the limit.
* **Text is slower than in lexbor**: 0.10 to 0.14 of its whole-parser speed on `text` (see "Speed").
* **Input** is bytes, taken as UTF-8: encoding detection is not done, a byte order mark stays in the text as U+FEFF, and
  bytes that are not valid UTF-8 pass through as they are, where a browser gives U+FFFD. Offsets in the tree are 32
  bits wide; an input of 4 GiB or more was not tried.
* **Memory** is the tree (64 bytes a node, 20 bytes an attribute) and one vector of the bytes of names, text and
  values; an input without a CR is read where it is, and one with a CR is copied.
* **Processing instructions** follow the tokenizer states 13.2.5.72 to 13.2.5.76 of the text of the standard read on
  2026-12-20.
* **Proofs**: the `.rs` wrapper files are proved memory safe, not proved free of aborts. The build was run on this
  machine, with Rattle at commit `3237c1496`; other commits were not tried.
* **Platform**: tried on Linux x86-64 with `nightly-2026-08-15`; other platforms and toolchains were not tried. Timing is for one core of one machine; the
  lexbor figures are for the build described in "Speed".

## Origin and licences

The code is MIT ([LICENSE](LICENSE)), and was taken from the HTML parser of a larger program of the same author;
[CHANGES.md](CHANGES.md) lists what differs. It is written from the HTML Standard (WHATWG, CC BY 4.0, with the portions
in source code under the BSD 3-Clause License) and its `entities.json`: see [NOTICE.md](NOTICE.md) and
[LICENSE-WHATWG](LICENSE-WHATWG). html5lib-tests (MIT) and web-platform-tests (3-Clause BSD) are test data that the
reader downloads; lexbor (Apache-2.0) is a reference that the reader builds. None of the three is in this repository.

## Sources

* HTML Standard, 13.2 to 13.5 (parsing): <https://html.spec.whatwg.org/multipage/parsing.html>, read on 2026-12-19 and
  2026-12-20, and <https://html.spec.whatwg.org/entities.json>.
* html5lib-tests: <https://github.com/html5lib/html5lib-tests>. web-platform-tests:
  <https://github.com/web-platform-tests/wpt>. lexbor: <https://github.com/lexbor/lexbor>.
* Rattle: <https://github.com/anthropics/rattle>.
