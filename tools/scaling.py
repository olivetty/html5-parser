#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Times the parser on shapes of hostile input, at sizes that double, to see how the time grows.

Usage: python3 -I tools/scaling.py BENCH [--core N] [--sizes 5000,10000,20000,40000] [SHAPE...]
BENCH is a `bench` binary (the example of this crate, built by cargo or by Rattle). Each shape is a document made of
a repeated piece of markup (listed below), SIZE pieces long. For each shape and size the tool runs `bench parse FILE 1`
(one round that is not timed and one that is) three times, takes the median of the three wall times of the process,
and prints half of it: the time of one parse in milliseconds, with the start of the process and the reading of the file
in it, and the factor over the time for the size before: near 2 where the time grows with the size, near 4 where it
grows with its square. A run that takes more than 60 s is stopped and printed as `>60000`. Each run has no core dump
and at most 8 GiB of address space, and its output is a file of at most 1 MiB. `--core N` pins each run with
`taskset -c N`. A shape that is not named is not run."""
import os, resource, statistics, subprocess, sys, tempfile, time


def limits():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (8 << 30, 8 << 30))
    resource.setrlimit(resource.RLIMIT_FSIZE, (1 << 20, 1 << 20))


def wall_time(cmd, seconds=60):
    """The wall time of one run in seconds, or None if it did not end in `seconds` or failed."""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        start = time.monotonic()
        try:
            p = subprocess.run(cmd, stdout=out, stderr=err, timeout=seconds, preexec_fn=limits)
        except subprocess.TimeoutExpired:
            return None
        t = time.monotonic() - start
        if p.returncode != 0:
            err.seek(0)
            sys.exit(f'{cmd} failed ({p.returncode}): {err.read(200).decode("utf-8", "replace")}')
        return t


SHAPES = {
    'div':        ('N nested <div> (a start tag looks through the stack of open elements for a p)',
                   lambda n: '<div>' * n + 'x' + '</div>' * n),
    'ul-li':      ('N times <ul><li>, nested',
                   lambda n: '<ul><li>' * n),
    'div-p':      ('N times <div><p>',
                   lambda n: '<div><p>' * n),
    'span':       ('N nested <span> (not a special element)',
                   lambda n: '<span>' * n + 'x'),
    'b':          ('N nested <b>',
                   lambda n: '<b>' * n + 'x'),
    'p':          ('N times <p>, each closing the one before',
                   lambda n: '<p>' * n),
    'table-td':   ('N times <table><tr><td>, nested',
                   lambda n: '<table><tr><td>' * n),
    'svg-g':      ('N nested <g> inside <svg>',
                   lambda n: '<svg>' + '<g>' * n),
    'b-i-misnest': ('N times <b><i>, then N times </b></i> (the adoption agency)',
                    lambda n: '<p>' + '<b><i>' * n + '</b></i>' * n),
    'a-p-misnest': ('N times <a><p>x</a>',
                    lambda n: '<a><p>x</a>' * n),
    'attrs':      ('one start tag with N attributes of different names',
                   lambda n: '<a ' + ' '.join(f'a{i}=1' for i in range(n)) + '>'),
    'attr-value': ('one attribute whose value is N bytes',
                   lambda n: '<a href="' + 'x' * n + '">'),
    'comment':    ('one comment of N bytes',
                   lambda n: '<!--' + 'x' * n + '-->'),
}


def main(bench, core, sizes, names):
    pin = ['taskset', '-c', str(core)] if core is not None else []
    print('time of one parse in ms, and its factor over the time for the size before; the sizes N are '
          + ', '.join(str(s) for s in sizes) + '\n')
    for name in names:
        what, make = SHAPES[name]
        times = []
        for n in sizes:
            with tempfile.TemporaryDirectory() as d:
                path = os.path.join(d, 'in.html')
                open(path, 'w').write(make(n))
                runs = []
                for _ in range(3):
                    t = wall_time(pin + [bench, 'parse', path, '1'])
                    if t is None:
                        break
                    runs.append(t)
                times.append(statistics.median(runs) / 2 * 1e3 if len(runs) == 3 else None)
        cells = []
        for i, t in enumerate(times):
            if t is None:
                cells.append('   >60000')
            else:
                before = times[i - 1] if i > 0 else None
                cells.append(f'{t:9.2f}' + (f' x{t / before:.1f}' if before else ''))
        print(f'{name:12} {what}')
        print(f'{"":12} ' + '  '.join(cells), flush=True)


if __name__ == '__main__':
    args = sys.argv[1:]
    if not args or args[0].startswith('-'):
        print(__doc__)
        sys.exit(2)
    bench, core, sizes, names = args[0], None, [5000, 10000, 20000, 40000], []
    rest = args[1:]
    while rest:
        if rest[0] == '--core':
            core, rest = int(rest[1]), rest[2:]
        elif rest[0] == '--sizes':
            sizes, rest = [int(x) for x in rest[1].split(',')], rest[2:]
        else:
            names, rest = rest, []
    for n in names:
        if n not in SHAPES:
            sys.exit(f'unknown shape {n}: {", ".join(SHAPES)}')
    main(bench, core, sizes, names or list(SHAPES))
