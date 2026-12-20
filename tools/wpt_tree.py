#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Runs the tree construction tests of web-platform-tests (https://github.com/web-platform-tests/wpt, BSD-3-Clause:
html/syntax/parsing/resources/*.dat, the format of html5lib-tests) against this crate.

Usage: python3 -I tools/wpt_tree.py DAT_DIR OUT_DIR [NAME...]
DAT_DIR is the `html/syntax/parsing/resources` folder of a checkout of web-platform-tests: it is read, never copied
into this repository. With NAME... only the files with those names (without `.dat`) run. The binary is the example
`dump` (BIN names it; the default is target/release/examples/dump, so run `cargo build --release --examples` first).
Each test is one process of `dump` with the input on its standard input: a test with `#document-fragment` runs
with `--fragment CONTEXT`, one marked `#script-on` with `--scripting`, all others with scripting off. The tree that it
prints is compared with the test's `#document` section. Writes OUT_DIR/failures.txt, prints the passes of each file,
and exits 1 if any test failed."""
import glob, os, resource, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
BIN = os.environ.get('BIN', os.path.join(HERE, '..', 'target', 'release', 'examples', 'dump'))


def tests(path):
    """The tests of one .dat file, read as html5lib's TestData reads them: a line starting with # is a heading, #data
    starts a test, and each section loses its last newline."""
    out, cur, key = [], None, None
    for line in open(path, 'rb').read().splitlines(keepends=True):
        if line.startswith(b'#'):
            heading = line[1:].strip().decode()
            if heading == 'data' and cur is not None:
                out.append(cur)
                cur = None
            if cur is None:
                cur = {}
            key = heading
            cur[key] = b''
        elif key is not None:
            cur[key] += line
    if cur is not None:
        out.append(cur)
    for t in out:
        for k, v in t.items():
            if v.endswith(b'\n'):
                t[k] = v[:-1]
    return out


def limits():
    """For each run of the program under test: no core dump, at most 8 GiB of address space, and at most 64 MiB in each
    file that it writes."""
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (8 << 30, 8 << 30))
    resource.setrlimit(resource.RLIMIT_FSIZE, (64 << 20, 64 << 20))


def run_limited(cmd, data, seconds=60):
    """Runs cmd with `data` on its standard input, its output going to files (so that a program that loops cannot fill
    this program's memory). Returns its exit code, standard output and standard error (at most 64 MiB each)."""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        p = subprocess.run(cmd, input=data, stdout=out, stderr=err, timeout=seconds, preexec_fn=limits)
        out.seek(0)
        err.seek(0)
        return p.returncode, out.read(), err.read()


def dump(test):
    cmd = [BIN]
    if 'script-on' in test:
        cmd.append('--scripting')
    context = test.get('document-fragment', b'').strip()
    if context:
        cmd += ['--fragment', context.decode('utf-8', 'replace')]
    code, out, err = run_limited(cmd, test['data'])
    if code != 0:
        return f'dump exited with {code}: {err.decode("utf-8", "replace")[-300:]}'
    return out.decode('utf-8', 'replace').rstrip('\n')


def main(dat_dir, out_dir, names):
    os.makedirs(out_dir, exist_ok=True)
    per, fails = {}, []
    for path in sorted(glob.glob(os.path.join(dat_dir, '*.dat'))):
        name = os.path.basename(path)[:-4]
        if names and name not in names:
            continue
        for i, t in enumerate(tests(path)):
            if 'document' not in t:
                continue
            want = t['document'].decode('utf-8', 'replace').rstrip('\n')
            mine = dump(t)
            p = per.setdefault(name, [0, 0])
            ok = mine == want
            p[0 if ok else 1] += 1
            if not ok:
                fails.append(f'== {name}:{i} scripting={"script-on" in t} '
                             f'context={t.get("document-fragment", b"").decode()}\n'
                             f'{t["data"].decode("utf-8", "replace")}\n-- want\n{want}\n-- got\n{mine}\n')
    open(os.path.join(out_dir, 'failures.txt'), 'w').write('\n'.join(fails))
    total = [0, 0]
    for f, (ok, bad) in sorted(per.items()):
        print(f'{f:<40} {ok:5} pass {bad:5} fail')
        total[0] += ok
        total[1] += bad
    print(f'{"all":<40} {total[0]:5} pass {total[1]:5} fail')
    return total[1] == 0


if __name__ == '__main__':
    if len(sys.argv) < 3:
        print(__doc__)
        sys.exit(2)
    sys.exit(0 if main(sys.argv[1], sys.argv[2], sys.argv[3:]) else 1)
