#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Compares this crate with lexbor (https://github.com/lexbor/lexbor, Apache-2.0, a C HTML5 parser) on files.

Usage: python3 -I tools/compare_lexbor.py COMMAND --lexbor LEXBOR_CMP [options] FILE...
LEXBOR_CMP is the program built from tools/lexbor_cmp.c (its header says how). Commands:
  tags   --tokens TOKENS    the start and end tags that lexbor's tokenizer reads, and those of the `tokens` example
                            (TOKENS), each file: the same list in the same order, or not
  trees  --dump DUMP        the tree that lexbor's parser builds and the one that the `dump` example (DUMP) prints,
                            both in the format of the tests of html5lib: the same lines, or not
  speed  --ours NAME=BENCH  the speed of lexbor's tokenizer (`tokenize`) and whole parser (`parse`) against each
                            `bench` binary (BENCH, the cargo one or the one that Rattle built), with its label NAME
                            (repeat --ours); options --core N (taskset -c N, default: none), --runs R (default 7) and
                            --rounds K (rounds in each run, default 50). For each file and mode: R runs of each program,
                            interleaved (the order turns by one at each run), each over K timed rounds with the file in
                            memory; the speed of a run is the median of its K rounds' speeds, in MB/s (10^6 bytes per
                            second), so that a round that another process slowed does not count; then the median of
                            the R runs' speeds, the least and the greatest, and the ratio of each program's median to
                            lexbor's.
Output is never read whole: `tags` and `trees` compare line by line as the programs write, and `trees` also hashes
each dump (SHA-256) without keeping it, and stops at --max-output bytes (default 1 GiB: a deep tree makes a dump whose
size grows with the square of its depth, which is then reported as not compared). Every run of lexbor_cmp or of the
examples has no core dump and at most 8 GiB of address space.
--anonymous prints `file 1`, `file 2`, ... where it would print a file's name, and sizes but no path.
`speed` prints the load average before and after, which belongs next to a timing."""
import argparse, hashlib, itertools, os, resource, statistics, subprocess, sys, tempfile

CAP = 1 << 30  # bytes of output that are read from one run of a program, unless --max-output says otherwise


def limits():
    """For each run of a program under test: no core dump and at most 8 GiB of address space."""
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_AS, (8 << 30, 8 << 30))


def run_small(cmd, seconds=900):
    """Runs a program whose output is a few lines (a timing); its output goes to a file that is at most 1 MiB."""
    with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
        def limited():
            limits()
            resource.setrlimit(resource.RLIMIT_FSIZE, (1 << 20, 1 << 20))
        p = subprocess.run(cmd, stdout=out, stderr=err, timeout=seconds, preexec_fn=limited)
        out.seek(0)
        err.seek(0)
        if p.returncode != 0:
            sys.exit(f'{cmd[0]} failed ({p.returncode}): {err.read(300).decode("utf-8", "replace")}')
        return out.read()


class Stream:
    """The standard output of a program, read in pieces: never all at once. `lines()` gives its lines, `digest()` the
    SHA-256 of all of it, with its size and its count of lines. Either gives up (`too_big`) after `cap` bytes, and
    then the program is killed."""

    def __init__(self, cmd, cap):
        self.cmd, self.cap, self.too_big = cmd, cap, False
        self.p = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, preexec_fn=limits)

    def lines(self):
        n = 0
        for line in self.p.stdout:
            n += len(line)
            if n > self.cap:
                self.too_big = True
                break
            yield line
        self.close()

    def digest(self):
        h, n, count = hashlib.sha256(), 0, 0
        while True:
            chunk = self.p.stdout.read(1 << 20)
            if not chunk:
                break
            n += len(chunk)
            count += chunk.count(b'\n')
            h.update(chunk)
            if n > self.cap:
                self.too_big = True
                break
        self.close()
        return h.hexdigest(), n, count

    def close(self):
        if self.p.poll() is None and self.too_big:
            self.p.kill()
        self.p.stdout.close()
        code = self.p.wait()
        if code != 0 and not self.too_big:
            sys.exit(f'{self.cmd[0]} failed ({code})')


def labels(files, anonymous):
    return [f'file {i + 1}' if anonymous else os.path.basename(f) for i, f in enumerate(files)]


def load():
    return open('/proc/loadavg').read().split()[:3]


def our_tags(args, f, cap):
    """The tags of the `tokens` example as `S name` and `E name` lines, as lexbor_cmp tags prints them."""
    for line in Stream([args.tokens, '--hex', f], cap).lines():
        fields = line.decode('ascii').split()
        if fields and fields[0] in ('S', 'E'):
            name = bytes.fromhex(fields[1]).decode('utf-8', 'replace') if len(fields) > 1 else ''
            yield f'{fields[0]} {name}\n'.encode('utf-8')


def first_difference(a, b):
    for i, (x, y) in enumerate(itertools.zip_longest(a, b)):
        if x != y:
            return i, x, y
    return None


def tags(args):
    bad = 0
    for name, f in zip(labels(args.files, args.anonymous), args.files):
        theirs = Stream([args.lexbor, 'tags', f], args.max_output)
        # lexbor writes `S name` and `E name`, one a line: the same lines as our_tags yields.
        count = [0]

        def counted():
            for line in our_tags(args, f, args.max_output):
                count[0] += 1
                yield line
        diff = first_difference(theirs.lines(), counted())
        same = diff is None
        bad += not same
        print(f'{name}: {count[0]} tags, {"the same in the same order" if same else "DIFFERENT"}')
        if not same:
            i, x, y = diff
            print(f'  first difference at tag {i}: lexbor {x!r}, ours {y!r}')
    return bad


def trees(args):
    bad = 0
    for name, f in zip(labels(args.files, args.anonymous), args.files):
        theirs = Stream([args.lexbor, 'tree', f], args.max_output)
        ours = Stream([args.dump, f], args.max_output)
        d1, n1, c1 = theirs.digest()
        d2, n2, c2 = ours.digest()
        if theirs.too_big or ours.too_big:
            print(f'{name}: NOT COMPARED: a dump is larger than {args.max_output} bytes (the depth of the tree makes the '
                  f'text grow with its square)')
            bad += 1
        elif d1 == d2:
            print(f'{name}: {c2} lines, {n2} bytes, the same tree, line for line (SHA-256 of the dump {d2[:16]})')
        else:
            bad += 1
            print(f'{name}: {c2} lines, DIFFERENT (lexbor {c1} lines, SHA-256 {d1[:16]}; ours {d2[:16]})')
            diff = first_difference(Stream([args.lexbor, 'tree', f], args.max_output).lines(),
                                    Stream([args.dump, f], args.max_output).lines())
            if diff:
                i, x, y = diff
                print(f'  first difference at line {i + 1}: lexbor {x!r}, ours {y!r}')
    return bad


def speed_of(cmd):
    """The speed of one run: the median of the speeds of its rounds (the line `rounds: ...` that each program prints,
    in MB/s), so that a round that another process on the machine slowed does not count."""
    out = run_small(cmd).decode('ascii').splitlines()
    rounds = [float(x) for x in out[1].split()[1:]]
    return statistics.median(rounds)


def speed(args):
    ours = [o.split('=', 1) for o in args.ours]
    pin = ['taskset', '-c', str(args.core)] if args.core is not None else []
    print(f'load average before: {" ".join(load())}')
    head = f'{"":10} {"bytes":>10} {"lexbor":>8}' + ''.join(f' {n:>8} {n + "/lexbor":>13}' for n, _ in ours)
    for mode in ('tokenize', 'parse'):
        print(f'\n{mode} (median of {args.runs} runs of {args.rounds} rounds, MB/s):')
        print(head)
        for name, f in zip(labels(args.files, args.anonymous), args.files):
            samples = {'lexbor': []}
            for n, _ in ours:
                samples[n] = []
            for r in range(args.runs):
                # interleaved, and the order rotates, so that a drift in the machine's load does not favour one
                order = [('lexbor', [args.lexbor])] + [(n, [b]) for n, b in ours]
                order = order[r % len(order):] + order[:r % len(order)]
                for n, prog in order:
                    samples[n].append(speed_of(pin + prog + [mode, f, str(args.rounds)]))
            med = {n: statistics.median(v) for n, v in samples.items()}
            cells = ''.join(f' {med[n]:8.1f} {med[n] / med["lexbor"]:13.2f}' for n, _ in ours)
            print(f'{name:10} {os.path.getsize(f):10d} {med["lexbor"]:8.1f}{cells}')
            print(f'{"":10} min/max of lexbor {min(samples["lexbor"]):.1f}/{max(samples["lexbor"]):.1f}' +
                  ''.join(f'; {n} {min(samples[n]):.1f}/{max(samples[n]):.1f}' for n, _ in ours))
    print(f'\nload average after: {" ".join(load())}')
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('command', choices=['tags', 'trees', 'speed'])
    ap.add_argument('--lexbor', required=True)
    ap.add_argument('--tokens')
    ap.add_argument('--dump')
    ap.add_argument('--ours', action='append', default=[])
    ap.add_argument('--core', type=int)
    ap.add_argument('--runs', type=int, default=7)
    ap.add_argument('--rounds', type=int, default=50)
    ap.add_argument('--anonymous', action='store_true')
    ap.add_argument('--max-output', type=int, default=CAP, help='bytes of output to read from one run (default 1 GiB)')
    ap.add_argument('files', nargs='+')
    args = ap.parse_args()
    need = {'tags': args.tokens, 'trees': args.dump, 'speed': args.ours}[args.command]
    if not need:
        ap.error(f'{args.command} needs {"--ours" if args.command == "speed" else "--tokens" if args.command == "tags" else "--dump"}')
    bad = {'tags': tags, 'trees': trees, 'speed': speed}[args.command](args)
    sys.exit(1 if bad else 0)


if __name__ == '__main__':
    main()
