#!/usr/bin/env python3
# Copyright 2026 olivetty (https://github.com/olivetty)
# SPDX-License-Identifier: MIT
"""Writes synthetic HTML documents for timing, the same bytes every time (a fixed seed).

Usage: python3 -I tools/gen_docs.py KIND SIZE OUT_FILE
KIND is one of
  elements  a page of about SIZE elements: nested divs, sections, paragraphs with links, lists, a table, forms
            and inline formatting, with attributes and character references in the text (about 45 bytes an element)
  text      about SIZE bytes of paragraphs: long runs of text with character references, few tags
  tags      about SIZE bytes of dense small elements: `<i>a</i><b>b</b>` and attributes, little text
  table     a table of SIZE rows of 6 cells each
  inline    SIZE small tables, each cell holding misnested formatting elements that the adoption agency has to repair
            (a cell's end clears the list of active formatting elements, so the tree stays shallow: the same elements
            in the body, with no cell, make a tree whose depth and whose dump grow with the size of the input)
Everything is made from a fixed list of words and a generator seeded with 20261220, so the output of one KIND and
SIZE is always the same file. No page of any site is used or copied."""
import random, sys

WORDS = ('alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau upsilon phi '
         'chi psi omega river stone cloud engine window garden bridge market signal copper velvet harbor meadow lantern '
         'quartz ribbon saddle timber valley whistle yellow zephyr').split()
REFS = ['&amp;', '&lt;', '&gt;', '&quot;', '&nbsp;', '&copy;', '&#8212;', '&#x2019;', '&eacute;', '&hellip;']
CLASSES = ['a', 'row', 'col-6', 'nav-item', 'card body', 'x y z', 'main', 'footer-link']


def words(r, n):
    out = []
    for _ in range(n):
        out.append(r.choice(WORDS))
        if r.random() < 0.06:
            out.append(r.choice(REFS))
    return ' '.join(out)


def elements(r, count):
    out = ['<!DOCTYPE html>\n<html lang="en"><head><meta charset="utf-8"><title>', words(r, 4), '</title>',
           '<style>body{margin:0}</style></head><body>\n']
    made = 0
    while made < count:
        kind = r.random()
        if kind < 0.30:
            n = r.randint(1, 4)
            out.append(f'<div class="{r.choice(CLASSES)}" id="d{made}"><p>{words(r, r.randint(3, 14))} '
                       f'<a href="/p/{made}" title="{words(r, 2)}">{words(r, 2)}</a> <b>{words(r, 1)}</b></p>')
            out.append('</div>\n')
            made += 4
        elif kind < 0.55:
            items = r.randint(2, 7)
            out.append('<ul class="list">' + ''.join(f'<li><span>{words(r, 2)}</span></li>' for _ in range(items)) + '</ul>\n')
            made += 1 + 2 * items
        elif kind < 0.70:
            out.append(f'<section><h2>{words(r, 3)}</h2><p>{words(r, 20)}<br>{words(r, 8)}</p></section>\n')
            made += 4
        elif kind < 0.82:
            rows = r.randint(1, 4)
            out.append('<table class="t"><tr><th>' + words(r, 1) + '</th><th>' + words(r, 1) + '</th></tr>' +
                       ''.join(f'<tr><td>{words(r, 2)}</td><td><i>{words(r, 1)}</i></td></tr>' for _ in range(rows)) +
                       '</table>\n')
            made += 4 + 4 * rows
        elif kind < 0.90:
            out.append(f'<form action="/f" method="post"><label for="i{made}">{words(r, 2)}</label>'
                       f'<input id="i{made}" name="n{made}" value="{words(r, 1)}"><select><option>{words(r, 1)}'
                       f'<option>{words(r, 1)}</select><button type="submit">go</button></form>\n')
            made += 8
        else:
            out.append(f'<p>{words(r, 6)} <em>{words(r, 2)}</em> <code>{words(r, 1)}</code> '
                       f'<img src="/i/{made}.png" alt="{words(r, 2)}"> {words(r, 5)}</p>\n')
            made += 5
    out.append('</body></html>\n')
    return ''.join(out)


def text(r, size):
    out, total = ['<!DOCTYPE html><html><head><title>t</title></head><body>'], 0
    while total < size:
        p = f'<p>{words(r, r.randint(60, 200))}</p>\n'
        out.append(p)
        total += len(p)
    out.append('</body></html>')
    return ''.join(out)


def tags(r, size):
    out, total = ['<!DOCTYPE html><html><head></head><body>'], 0
    while total < size:
        s = (f'<i class="{r.choice(CLASSES)}">a</i><b id="x{total}">b</b><span title="t">c</span>'
             f'<a href="/{total}" rel="n">d</a><br><em>e</em>')
        out.append(s)
        total += len(s)
    out.append('</body></html>')
    return ''.join(out)


def table(r, rows):
    cells = ''.join(f'<td>{words(r, 2)}</td>' for _ in range(6))
    return '<!DOCTYPE html><html><body><table>' + ''.join(f'<tr>{cells}</tr>' for _ in range(rows)) + '</table></body></html>'


def inline(r, count):
    forms = ['<b><i>{w}</b></i>', '<a href="/x"><b>{w}</a></b>', '<p><b>{w}<p><i>{w}</b>', '<i><p>{w}</i></p>',
             '<font color=red><b>{w}</font></b>', '<nobr>{w}<nobr>{w}']
    return '<!DOCTYPE html><html><body>' + ''.join(
        '<table><tr><td>' + r.choice(forms).format(w=r.choice(WORDS)) + '</td></tr></table>\n' for _ in range(count))


def main(kind, size, out):
    r = random.Random(20261220)
    make = {'elements': elements, 'text': text, 'tags': tags, 'table': table, 'inline': inline}[kind]
    open(out, 'w', encoding='utf-8').write(make(r, size))


if __name__ == '__main__':
    if len(sys.argv) != 4 or sys.argv[1] not in ('elements', 'text', 'tags', 'table', 'inline'):
        print(__doc__)
        sys.exit(2)
    main(sys.argv[1], int(sys.argv[2]), sys.argv[3])
