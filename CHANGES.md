# Changes

This code was taken from the HTML parser of a larger program of the same author, where it had no public API: its only
caller was a Markdown writer that is not part of this repository. What differs here, and how each difference was
checked.

## The proved code is the same code

`src/tokenizer.rt`, `src/tree.rt`, `src/html_tables.rt` and `src/tree_tables.rt` are the files of the original, with two
kinds of difference, and no other:

* the licence line of the header (`SPDX-License-Identifier: MIT`);
* the comments at the top of `tokenizer.rt` and `tree.rt` that named the original program's own document and pages:
  one reference to a file that is not here, and four lines of `tree.rt` that said why scripting is off and which parts of
  the standard are left out (now: the parts, without the reason).

Checked by `diff` of each file against the original: the lines above are the whole difference, in code and in contracts.
`tools/html_tables.py` and `tools/tree_tables.py` were run against a fresh `entities.json` of the standard and give
`src/html_tables.rt` and `src/tree_tables.rt` byte for byte.

The proofs are the original's `proofs/Invariants.antt` with the crate name changed (`Rattle.html5_parser.crate.given`)
and the invariants of an unrelated decoder's loop taken out, and `proofs/Lib.antt` without the goals for the original
program's system calls. Nothing was weakened: no contract was changed, and the build has no `proved = False`,
`--unproved` or `axioms`.

## What is new

* **The public API** (`src/document.rs`, `src/tokens.rs`, `src/dump.rs`, `src/lib.rs`): the original handed its caller
  the tree as a vector of words and a table of offsets, which a caller had to know how to read. Here `parse`,
  `parse_with` and `parse_fragment` give a `Document` and `Node` handles with names, namespaces, attributes, text,
  comments, doctypes, template contents, `children()` and `descendants()`; `Tokenizer` is a lending iterator over
  `Token`s; `Document::dump` writes the format of the html5lib and web-platform-tests tree files. These files are Rattle's
  Rust dialect (`.rs`): the build proves them memory safe, and each `+`, index and cast in them has a run-time check.
* **`src/lib.rt`**, the root of the Rattle build, and **`build.rs`**, which for the cargo build writes the `.rt`
  files without the lines that only Rattle reads (`#[total]`, `requires`, `ensures`) to `OUT_DIR`. `src/lib.rs` includes
  them. Cargo does not need Rattle. (The original had the same trick in its fuzzing crate.)
* **Tests** (`tests/`): the table of trees worked out by hand, the walking API, the numeric references (every code
  point from `&#x0;` to `&#x110000;`, in hex and in decimal, against Rust's own UTF-8 encoder), and the hostile inputs.
  **Fuzz targets** (`fuzz/`). **Tools** (`tools/`): the two suites, the planted bugs, the timings and the lexbor
  comparison.

## What a build or a test found in the new code

* `Document::word` checks `field < 16` before it calls `tree::get`. Rattle's build refused the first version of the
  wrapper: `get` requires `f < 16`, and that requirement is a goal even in the `.rs` file that calls it
  (`document-impl-Document-word`, `get-requires`).
* The API copies an input only if it has a CR (the standard's input stream preprocessing turns CR LF and CR into LF),
  and reads any other where it is. `tests/tree.rs` (`an_input_with_cr_gives_the_tree_of_the_same_input_with_lf`) checks
  that the tree of each of its inputs is the same with its LFs written as LF, as CR LF and as CR, as a document and as a
  fragment.

## Not changed

* The proved files are not split. `tokenizer.rt` has 1,688 lines and `tree.rt` 3,505: the contracts and the loop
  invariants of each function sit in `proofs/Invariants.antt` by name, and the original's rule is to split a proved file
  only together with its proofs.
* Nothing in the parser was changed for speed, or for the quadratic cases that `tools/scaling.py` shows (README, "Limits").
