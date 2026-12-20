#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Writes seed corpora for the two fuzz targets from the inputs of the test suites.

Usage: python3 -I tools/seed_corpus.py WPT_DAT_DIR HTML5LIB_TOKENIZER_DIR OUT_DIR
WPT_DAT_DIR is `html/syntax/parsing/resources` of web-platform-tests and HTML5LIB_TOKENIZER_DIR the `tokenizer` folder
of html5lib-tests; they are read, never copied into this repository. OUT_DIR/tree gets one file for each tree
construction test (the byte that picks the parse, then the test's `#data`) and OUT_DIR/tokenizer one for each
tokenizer test and initial state (the byte that picks the state, then the input). The byte's meaning is the one that
the targets in fuzz/fuzz_targets read."""
import glob, json, os, re, sys

CONTEXTS = ['div', 'body', 'html', 'table', 'tbody', 'tr', 'td', 'select', 'template', 'script', 'svg', 'annotation-xml']
STATES = {'Data state': 0, 'RCDATA state': 1, 'RAWTEXT state': 2, 'Script data state': 3, 'PLAINTEXT state': 4,
          'CDATA section state': 5}
LAST = ['', 'title', 'textarea', 'style', 'xmp', 'script', 'noscript', 'plaintext']


def tests(path):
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


def main(dat_dir, tok_dir, out):
    os.makedirs(os.path.join(out, 'tree'), exist_ok=True)
    os.makedirs(os.path.join(out, 'tokenizer'), exist_ok=True)
    n = 0
    for path in sorted(glob.glob(os.path.join(dat_dir, '*.dat'))):
        for i, t in enumerate(tests(path)):
            if 'data' not in t:
                continue
            context = t.get('document-fragment', b'').strip().decode('utf-8', 'replace')
            name = context.split(' ')[-1]
            pick = CONTEXTS.index(name) + 1 if name in CONTEXTS else 0
            first = (pick << 1) | (1 if 'script-on' in t else 0)
            open(os.path.join(out, 'tree', f'{os.path.basename(path)[:-4]}-{i}'), 'wb').write(bytes([first]) + t['data'])
            n += 1
    m = 0
    for path in sorted(glob.glob(os.path.join(tok_dir, '*.test'))):
        data = json.load(open(path, encoding='utf-8'))
        for i, t in enumerate(data.get('tests', [])):
            text = t['input']
            if t.get('doubleEscaped'):
                text = re.sub(r'\\u([0-9A-Fa-f]{4})', lambda mm: chr(int(mm.group(1), 16)), text)
            last = t.get('lastStartTag')
            for state in t.get('initialStates', ['Data state']):
                first = STATES[state] | ((LAST.index(last) if last in LAST else 0) << 4)
                open(os.path.join(out, 'tokenizer', f'{os.path.basename(path)[:-5]}-{i}-{STATES[state]}'), 'wb').write(
                    bytes([first]) + text.encode('utf-8', 'surrogatepass'))
                m += 1
    print(f'{n} tree seeds, {m} tokenizer seeds in {out}')


if __name__ == '__main__':
    if len(sys.argv) != 4:
        print(__doc__)
        sys.exit(2)
    main(*sys.argv[1:])
