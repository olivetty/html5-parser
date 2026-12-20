#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Plants bugs in the proved code, one at a time, and sees whether Rattle's build refuses each.

Usage: python3 -I tools/plant_bugs.py WORKSPACE [--tests [WPT_DAT_DIR HTML5LIB_TOKENIZER_DIR]] [NAME...]
WORKSPACE is a COPY of this repository (never the repository itself) that Bazel builds: it must hold a `user.bazelrc`
with `common --override_module=rattle=/path/to/rattle/rattle`. For each bug the tool edits src/tokenizer.rt or
src/tree.rt in that copy, runs `bazel build //:html5_parser`, prints whether the build was refused (and the first
error and goal that Rattle printed), and puts the file back, also if it is interrupted. With `--tests` it also runs
`cargo test --release` on the planted copy, and, when the two suite folders are given, the html5lib tokenizer tests
and the WPT tree tests (tools/html5lib.py, tools/wpt_tree.py), to say what the tests see of a bug that the proof does
not refuse. With NAME... only those bugs run. A bug can make a test hang or crash, so each command runs in its own
process group with core dumps off, and is killed after 60 s (the tests and the suites) or 2,400 s (the Bazel build); the tests run with at most 8 GiB of address space."""
import os, re, resource, signal, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))

# (name, file, text to replace, replacement, what the bug is)
BUGS = [
    ('doctype-bound', 'tokenizer.rt', 'if n - q >= 7 && ahead(input, q, b"doctype", true) {',
     'if n - q >= 6 && ahead(input, q, b"doctype", true) {',
     'the check before the keyword `doctype` (7 bytes) asks for 6: the position after it can pass the end'),
    ('numeric-entry', 'tokenizer.rt',
     '    let n = input.len();\n    if p >= n {\n        out.push(b\'&\');\n        out.push(b\'#\');\n        return p;\n    }\n    let c = input[p];',
     '    let n = input.len();\n    let c = input[p];',
     'a numeric reference at the end of the input reads input[p] without the entry check'),
    ('digits-cap', 'tokenizer.rt', '        if code < 0x110000 {\n            code = code * base + v;\n        }',
     '        code = code * base + v;',
     'the digits of a numeric reference keep growing past U+10FFFF: u32 overflow'),
    ('utf8-cast', 'tokenizer.rt', '} else if c < 0x800 {', '} else if c < 0x2000 {',
     'the 2-byte UTF-8 range is raised to 0x2000: (0xC0 + c / 64) as u8 loses bits'),
    ('seek-stuck', 'tokenizer.rt', "'seek: while q < n && CLASS[input[q] as usize] & stop == 0 {\n        q += 1;\n    }",
     "'seek: while q < n && CLASS[input[q] as usize] & stop == 0 {\n        q += 0;\n    }",
     'the loop that skips to a stop byte does not advance: it may never end'),
    ('get-unchecked', 'tree.rt', '    let i = i as usize;\n    if i < t.n.len() / W {\n        t.n[i * W + f]\n    } else {\n        0\n    }',
     '    let i = i as usize;\n    t.n[i * W + f]',
     'the read of a node word has no check that the node exists: an index past the end, and a product that may overflow'),
    ('pop-off-by-one', 'tree.rt', "        let e = t.open[n - 1];\n        t.open.truncate(n - 1);\n        if is_html(t, e, tag) {",
     "        let e = t.open[n];\n        t.open.truncate(n - 1);\n        if is_html(t, e, tag) {",
     'pop_until reads open[n] where it means open[n - 1]: an index past the end'),
    ('characters-stuck', 'tree.rt', "        process(t, k, &mut tok);\n        s = j;\n    }\n}",
     "        process(t, k, &mut tok);\n        s = s;\n    }\n}",
     'the loop over runs of characters does not advance: the measure does not fall'),
    ('stage-tag-bound', 'tree.rt', 'if i > 0 && i < TAG_STARTS.len() {', 'if i > 0 && i <= TAG_STARTS.len() {',
     'stage_tag allows tag number == the table length: an index past the end'),
    ('new-node-cast', 'tree.rt', '    if count >= 0xFFFF_FFF0 {\n        return 0;\n    }\n    let mut j = 0;',
     '    let mut j = 0;',
     'new_node has no limit on the number of nodes: `count as u32` may lose bits'),
    # The next two cannot abort or hang, so the proof accepts them; only the tests see them.
    ('lookup-wrong', 'tree.rt', '    if w < TAG_STARTS.len() && w + 1 < TAG_STARTS.len() {\n        word(w + 1)\n    } else {\n        0\n    }',
     '    if w < TAG_STARTS.len() && w + 1 < TAG_STARTS.len() {\n        word(w + 1)\n    } else {\n        124\n    }',
     'lookup answers 124, a real tag number, for a name that it does not know'),
    ('utf8-bound-wrong', 'tokenizer.rt', '} else if c < 0x800 {', '} else if c < 0x1000 {',
     'the 2-byte UTF-8 range is raised to 0x1000: a wrong byte, but no overflow'),
]


def limit(memory):
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    if memory:
        resource.setrlimit(resource.RLIMIT_AS, (memory, memory))


class Result:
    def __init__(self, returncode, stdout, stderr, timed_out):
        self.returncode, self.stdout, self.stderr, self.timed_out = returncode, stdout, stderr, timed_out


def run(cmd, cwd, extra_env=None, seconds=900, memory=None):
    """Runs cmd in its own process group with no core dump (a planted bug can crash or hang a test), and kills the
    whole group after `seconds`. With `memory` (bytes) the run has at most that much address space: for the tests, not
    for Bazel or the compilers."""
    env = dict(os.environ)
    env.update(extra_env or {})
    p = subprocess.Popen(cmd, cwd=cwd, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, env=env,
                         start_new_session=True, preexec_fn=lambda: limit(memory))
    try:
        out, err = p.communicate(timeout=seconds)
        return Result(p.returncode, out, err, False)
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        out, err = p.communicate()
        return Result(-9, out or '', err or '', True)
    except BaseException:
        os.killpg(p.pid, signal.SIGKILL)
        raise


def summary(out):
    err = next((l.strip() for l in out.splitlines() if l.startswith('error')), '')
    goal = next((l.strip() for l in out.splitlines() if l.strip().startswith('goal ')), '')
    return err[:160], goal[:160]


def tail_result(text, pat):
    return [l for l in text.splitlines() if re.search(pat, l)]


def main(workspace, tests, dirs, names):
    if not os.path.exists(os.path.join(workspace, 'user.bazelrc')):
        sys.exit('WORKSPACE needs a user.bazelrc that points Bazel at Rattle')
    if os.path.realpath(workspace) == os.path.realpath(os.path.join(HERE, '..')):
        sys.exit('WORKSPACE must be a copy of the repository, not the repository itself')
    results = []
    for name, file, old, new, what in BUGS:
        if names and name not in names:
            continue
        path = os.path.join(workspace, 'src', file)
        original = open(path, encoding='utf-8').read()
        assert original.count(old) == 1, f'{name}: the text to replace occurs {original.count(old)} times'
        open(path, 'w', encoding='utf-8').write(original.replace(old, new))
        try:
            build = run(['bazel', 'build', '//:html5_parser'], workspace, None, 2400)
            text = build.stdout + build.stderr
            refused = build.returncode != 0
            err, goal = summary(text)
            print(f'{name}: {"REFUSED" if refused else "ACCEPTED"}: {what}', flush=True)
            if refused:
                print(f'    {err}\n    {goal}', flush=True)
            line = {'name': name, 'refused': refused}
            if tests:
                run(['cargo', '+nightly-2026-08-15', 'test', '--release', '--no-run'], workspace, None, 900)
                c = run(['cargo', '+nightly-2026-08-15', 'test', '--release', '--no-fail-fast'], workspace, None, 60, 8 << 30)
                failed = tail_result(c.stdout + c.stderr, r'^test .* FAILED$')
                what_c = f'{len(failed)} tests fail' + (f' ({failed[0][5:-len(" ... FAILED")]}, ...)' if failed else '')
                if c.timed_out:
                    what_c += '; the run was killed after 60 s (a test does not end)'
                elif c.returncode != 0 and not failed:
                    what_c += f'; the run failed (exit {c.returncode}): ' + ' | '.join(
                        l.strip() for l in (c.stdout + c.stderr).splitlines() if 'error' in l or 'signal' in l)[:200]
                print(f'    cargo test --release: {what_c}', flush=True)
                if dirs:
                    run(['cargo', '+nightly-2026-08-15', 'build', '--release', '--examples'], workspace)
                    w = run([sys.executable, '-I', os.path.join(workspace, 'tools', 'wpt_tree.py'), dirs[0],
                             os.path.join(workspace, 'out', 'wpt')], workspace,
                            {'BIN': os.path.join(workspace, 'target', 'release', 'examples', 'dump')}, 60)
                    h = run([sys.executable, '-I', os.path.join(workspace, 'tools', 'html5lib.py'), dirs[1],
                             os.path.join(workspace, 'out', 'tok')], workspace,
                            {'BIN': os.path.join(workspace, 'target', 'release', 'examples', 'tokens')}, 60)
                    print(f'    WPT trees: {tail_result(w.stdout, r"^all ")}' + ('; killed after 60 s' if w.timed_out else ''))
                    print(f'    html5lib tokenizer: {tail_result(h.stdout, r"^all ")}' + ('; killed after 60 s' if h.timed_out else ''), flush=True)
        finally:
            open(path, 'w', encoding='utf-8').write(original)
        results.append(line)
    refused = sum(1 for r in results if r['refused'])
    print(f'{len(results)} bugs planted, {refused} refused by the build, {len(results) - refused} accepted')


if __name__ == '__main__':
    args = sys.argv[1:]
    if not args:
        print(__doc__)
        sys.exit(2)
    ws, tests, dirs, names = args[0], False, [], []
    rest = args[1:]
    if rest and rest[0] == '--tests':
        tests = True
        rest = rest[1:]
        if len(rest) >= 2 and os.path.isdir(rest[0]) and os.path.isdir(rest[1]):
            dirs, rest = rest[:2], rest[2:]
    names = rest
    main(ws, tests, dirs, names)
