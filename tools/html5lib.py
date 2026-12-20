#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Runs the tokenizer tests of html5lib-tests (https://github.com/html5lib/html5lib-tests, MIT) against this crate.

Usage: python3 -I tools/html5lib.py TOKENIZER_DIR OUT_DIR
TOKENIZER_DIR is the `tokenizer` folder of a checkout of html5lib-tests: it is read, never copied into this repository.
The binary is the example `tokens` (BIN names it; the default is target/release/examples/tokens, so run
`cargo build --release --examples` first). Each test runs once in each of its initial states, as one process of
`tokens --hex` with the input on its standard input. Tokens are compared (adjacent character tokens are joined, as the
tests' own format does); parse errors are not. The 4 tests of xmlViolation.test, which expect the XML coercion of the
standard's 13.2.9, are left out. Writes OUT_DIR/failures.txt, prints the passes of each file and exits 1 if any run
failed."""
import collections, glob, json, os, re, resource, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
BIN = os.environ.get('BIN', os.path.join(HERE, '..', 'target', 'release', 'examples', 'tokens'))
STATES = {'Data state': 'data', 'RCDATA state': 'rcdata', 'RAWTEXT state': 'rawtext', 'Script data state': 'script-data',
          'PLAINTEXT state': 'plaintext', 'CDATA section state': 'cdata-section'}


def unescape(s):
    return re.sub(r'\\u([0-9A-Fa-f]{4})', lambda m: chr(int(m.group(1), 16)), s)


def utf8(s):
    # Lone surrogates of the doubly escaped tests pass through the tokenizer as their bytes.
    return s.encode('utf-8', 'surrogatepass')


def expected(test):
    fix = unescape if test.get('doubleEscaped') else (lambda s: s)
    out = []
    for tok in test['output']:
        kind = tok[0]
        if kind == 'Character':
            data = utf8(fix(tok[1]))
            if out and out[-1][0] == 'C':
                out[-1] = ('C', out[-1][1] + data)
            else:
                out.append(('C', data))
        elif kind == 'StartTag':
            attrs = tuple(sorted((utf8(fix(k)), utf8(fix(v))) for k, v in tok[2].items()))
            out.append(('S', utf8(fix(tok[1])), attrs, len(tok) > 3 and tok[3] is True))
        elif kind == 'EndTag':
            out.append(('E', utf8(fix(tok[1]))))
        elif kind == 'Comment':
            out.append(('M', utf8(fix(tok[1]))))
        elif kind == 'ProcessingInstruction':
            out.append(('P', utf8(fix(tok[1])), utf8(fix(tok[2]))))
        elif kind == 'DOCTYPE':
            name, public, system, correct = tok[1:5]
            out.append(('D', None if name is None else utf8(fix(name)), None if public is None else utf8(fix(public)),
                        None if system is None else utf8(fix(system)), not correct))
        else:
            raise ValueError(kind)
    return out


def parse(text):
    """The tokens that `tokens --hex` wrote, in the form `expected` has."""
    h = lambda x: None if x == '~' else bytes.fromhex(x)
    out = []
    for line in text.split('\n'):
        if not line:
            continue
        fields = line.split(' ')
        kind = fields[0]
        if kind == 'C':
            data = h(fields[1])
            if out and out[-1][0] == 'C':
                out[-1] = ('C', out[-1][1] + data)
            else:
                out.append(('C', data))
        elif kind == 'S':
            attrs = []
            for a in fields[3:]:
                k, _, v = a.partition('=')
                attrs.append((h(k), h(v)))
            out.append(('S', h(fields[1]), tuple(sorted(attrs)), fields[2] == '1'))
        elif kind == 'E':
            out.append(('E', h(fields[1])))
        elif kind == 'M':
            out.append(('M', h(fields[1])))
        elif kind == 'P':
            out.append(('P', h(fields[1]), h(fields[2])))
        elif kind == 'D':
            out.append(('D', h(fields[1]), h(fields[2]), h(fields[3]), fields[4] == '1'))
        else:
            raise ValueError(line)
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


def run(state, last, data):
    cmd = [BIN, '--hex', '--state', state]
    if last:
        cmd += ['--last-start-tag', last]
    code, out, err = run_limited(cmd, data)
    if code != 0:
        return None, f'exit {code}: {err.decode("utf-8", "replace")[-200:]}'
    return parse(out.decode('ascii')), ''


def main(folder, out):
    os.makedirs(out, exist_ok=True)
    passed, failed = collections.Counter(), collections.Counter()
    lines = []
    for path in sorted(glob.glob(os.path.join(folder, '*.test'))):
        name = os.path.basename(path)
        data = json.load(open(path, encoding='utf-8'))
        if 'xmlViolationTests' in data:
            continue  # these expect the XML coercion of 13.2.9, which this tokenizer does not do
        for test in data.get('tests', []):
            text = unescape(test['input']) if test.get('doubleEscaped') else test['input']
            for state in test.get('initialStates', ['Data state']):
                want = expected(test)
                got, why = run(STATES[state], test.get('lastStartTag'), utf8(text))
                if got == want:
                    passed[name] += 1
                else:
                    failed[name] += 1
                    lines.append(f'{name} {test["description"]!r} {state} {text!r}\n  want {want!r}\n  got  {got!r} {why}')
    open(os.path.join(out, 'failures.txt'), 'w').write('\n'.join(lines) + '\n')
    for name in sorted(set(passed) | set(failed)):
        print(f'{name:32} {passed[name]:5} pass {failed[name]:5} fail')
    print(f'{"all":32} {sum(passed.values()):5} pass {sum(failed.values()):5} fail (runs: one per initial state)')
    return 0 if not failed else 1


if __name__ == '__main__':
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1], sys.argv[2]))
