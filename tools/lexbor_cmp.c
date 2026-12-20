// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

/* The reference side of tools/compare_lexbor.py: lexbor (https://github.com/lexbor/lexbor, Apache-2.0), a C HTML5
 * parser, on a file.
 *
 *   lexbor_cmp tokenize FILE [ROUNDS]   times lexbor's tokenizer alone (no tree): ROUNDS rounds over the file in memory
 *   lexbor_cmp parse FILE [ROUNDS]      times lexbor's whole parser (tokenizer and tree), freeing each tree
 *   lexbor_cmp tags FILE                prints the tags that its tokenizer reads: `S name` or `E name`, one a line
 *   lexbor_cmp tree FILE                prints the tree that its parser builds, in the format of the tree tests of
 *                                       html5lib (the one that `Document::dump` of html5-parser writes)
 *
 * `tokenize` and `parse` run one round that is not timed (it counts the nodes), and then ROUNDS timed rounds. They print
 * `BYTES bytes, COUNT tokens|nodes, SPEED MB/s` (10^6 bytes per second over all rounds) and then `rounds:` and each
 * round's own speed, as the `bench` example of html5-parser does. Build, with lexbor built
 * as a static library (-DLEXBOR_BUILD_STATIC=ON) in LEXBOR_BUILD from the sources in LEXBOR_SRC:
 *   cc -O3 -DNDEBUG -std=c99 -D_POSIX_C_SOURCE=199309L -DLEXBOR_STATIC -I$LEXBOR_SRC/source tools/lexbor_cmp.c \
 *      $LEXBOR_BUILD/liblexbor_static.a -o lexbor_cmp
 */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "lexbor/html/html.h"
#include "lexbor/html/tokenizer.h"
#include "lexbor/dom/dom.h"
#include "lexbor/tag/tag.h"

static unsigned char *slurp(const char *path, size_t *size) {
    FILE *f = fopen(path, "rb");
    if (!f) {
        fprintf(stderr, "cannot read %s\n", path);
        exit(1);
    }
    fseek(f, 0, SEEK_END);
    long n = ftell(f);
    fseek(f, 0, SEEK_SET);
    unsigned char *data = malloc(n ? n : 1);
    if (fread(data, 1, n, f) != (size_t) n) exit(1);
    fclose(f);
    *size = n;
    return data;
}

static double now(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + t.tv_nsec / 1e9;
}

static void report(size_t bytes, size_t count, const char *what, double total, int rounds, double *each) {
    printf("%zu bytes, %zu %s, %.1f MB/s\n", bytes, count, what, (double) bytes * rounds / total / 1e6);
    printf("rounds:");
    for (int i = 0; i < rounds; i++) printf(" %.1f", (double) bytes / each[i] / 1e6);
    printf("\n");
}

/* Tokens: characters are not counted, as in the `bench` example of html5-parser. */
static size_t token_count;

static lxb_html_token_t *counted(lxb_html_tokenizer_t *tkz, lxb_html_token_t *token, void *ctx) {
    if (token->tag_id != LXB_TAG__TEXT && token->tag_id != LXB_TAG__END_OF_FILE) token_count++;
    return token;
}

static lxb_html_token_t *tagged(lxb_html_tokenizer_t *tkz, lxb_html_token_t *token, void *ctx) {
    if (token->tag_id == LXB_TAG__TEXT || token->tag_id == LXB_TAG__EM_COMMENT || token->tag_id == LXB_TAG__EM_DOCTYPE ||
        token->tag_id == LXB_TAG__END_OF_FILE)
        return token;
    size_t len;
    const lxb_char_t *name = lxb_tag_name_by_id(token->tag_id, &len);
    if (name == NULL) name = lxb_tag_name_by_id_noi(token->tag_id, &len); /* a name that lexbor has no number for */
    printf("%c %.*s\n", (token->type & LXB_HTML_TOKEN_TYPE_CLOSE) ? 'E' : 'S', (int) len, name ? (const char *) name : "?");
    return token;
}

static void tokenize_with(lxb_html_tokenizer_token_f callback, const unsigned char *data, size_t n) {
    lxb_html_tokenizer_t *tkz = lxb_html_tokenizer_create();
    if (lxb_html_tokenizer_init(tkz) != LXB_STATUS_OK) exit(1);
    lxb_html_tokenizer_callback_token_done_set(tkz, callback, NULL);
    lxb_html_tokenizer_begin(tkz);
    lxb_html_tokenizer_chunk(tkz, data, n);
    lxb_html_tokenizer_end(tkz);
    lxb_html_tokenizer_destroy(tkz);
}

static size_t count_nodes(lxb_dom_node_t *n) {
    /* An explicit stack: a tree can be a million deep. */
    size_t total = 0, cap = 1024, top = 0;
    lxb_dom_node_t **stack = malloc(cap * sizeof *stack);
    stack[top++] = n;
    while (top > 0) {
        lxb_dom_node_t *x = stack[--top];
        total++;
        for (lxb_dom_node_t *c = x->first_child; c != NULL; c = c->next) {
            if (top == cap) stack = realloc(stack, (cap *= 2) * sizeof *stack);
            stack[top++] = c;
        }
    }
    free(stack);
    return total;
}

/* The tree, in html5lib's format. Attributes sort by their prefixed name, then by value. */
typedef struct {
    char *key;
    char *value;
} attr_t;

static int by_name(const void *a, const void *b) {
    const attr_t *x = a, *y = b;
    int c = strcmp(x->key, y->key);
    return c != 0 ? c : strcmp(x->value, y->value);
}

static void line(int depth, const char *s, size_t n) {
    fputs("| ", stdout);
    for (int i = 0; i < depth; i++) fputs("  ", stdout);
    fwrite(s, 1, n, stdout);
    fputc('\n', stdout);
}

static void children(lxb_dom_node_t *parent, int depth);

static void node_out(lxb_dom_node_t *node, int depth) {
    char *buf;
    size_t len;
    switch (node->type) {
    case LXB_DOM_NODE_TYPE_TEXT: {
        lexbor_str_t *d = &lxb_dom_interface_character_data(node)->data;
        buf = malloc(d->length + 3);
        buf[0] = '"';
        memcpy(buf + 1, d->data, d->length);
        buf[d->length + 1] = '"';
        line(depth, buf, d->length + 2);
        free(buf);
        break;
    }
    case LXB_DOM_NODE_TYPE_COMMENT: {
        lexbor_str_t *d = &lxb_dom_interface_character_data(node)->data;
        buf = malloc(d->length + 16);
        memcpy(buf, "<!-- ", 5);
        memcpy(buf + 5, d->data, d->length);
        memcpy(buf + 5 + d->length, " -->", 4);
        line(depth, buf, d->length + 9);
        free(buf);
        break;
    }
    case LXB_DOM_NODE_TYPE_DOCUMENT_TYPE: {
        lxb_dom_document_type_t *t = lxb_dom_interface_document_type(node);
        const lxb_char_t *name = lxb_dom_document_type_name(t, &len);
        buf = malloc(len + t->public_id.length + t->system_id.length + 32);
        size_t n;
        if (t->public_id.length || t->system_id.length)
            n = sprintf(buf, "<!DOCTYPE %.*s \"%.*s\" \"%.*s\">", (int) len, name ? (char *) name : "",
                        (int) t->public_id.length, t->public_id.data ? (char *) t->public_id.data : "",
                        (int) t->system_id.length, t->system_id.data ? (char *) t->system_id.data : "");
        else
            n = sprintf(buf, "<!DOCTYPE %.*s>", (int) len, name ? (char *) name : "");
        line(depth, buf, n);
        free(buf);
        break;
    }
    case LXB_DOM_NODE_TYPE_ELEMENT: {
        lxb_dom_element_t *el = lxb_dom_interface_element(node);
        const lxb_char_t *name = lxb_dom_element_local_name(el, &len);
        const char *prefix = node->ns == LXB_NS_SVG ? "svg " : node->ns == LXB_NS_MATH ? "math " : "";
        buf = malloc(len + 16);
        size_t n = sprintf(buf, "<%s%.*s>", prefix, (int) len, (char *) name);
        line(depth, buf, n);
        free(buf);
        size_t count = 0, cap = 8;
        attr_t *attrs = malloc(cap * sizeof *attrs);
        for (lxb_dom_attr_t *a = lxb_dom_element_first_attribute(el); a != NULL; a = lxb_dom_element_next_attribute(a)) {
            size_t nl, vl;
            const lxb_char_t *an = lxb_dom_attr_local_name(a, &nl);
            const lxb_char_t *av = lxb_dom_attr_value(a, &vl);
            const char *ap = a->node.ns == LXB_NS_XLINK ? "xlink " : a->node.ns == LXB_NS_XML ? "xml "
                : a->node.ns == LXB_NS_XMLNS ? "xmlns " : "";
            if (count == cap) attrs = realloc(attrs, (cap *= 2) * sizeof *attrs);
            attrs[count].key = malloc(strlen(ap) + nl + 1);
            sprintf(attrs[count].key, "%s%.*s", ap, (int) nl, (char *) an);
            attrs[count].value = malloc(vl + 1);
            memcpy(attrs[count].value, av ? (char *) av : "", vl);
            attrs[count].value[vl] = 0;
            count++;
        }
        qsort(attrs, count, sizeof *attrs, by_name);
        for (size_t i = 0; i < count; i++) {
            buf = malloc(strlen(attrs[i].key) + strlen(attrs[i].value) + 4);
            n = sprintf(buf, "%s=\"%s\"", attrs[i].key, attrs[i].value);
            line(depth + 1, buf, n);
            free(buf);
            free(attrs[i].key);
            free(attrs[i].value);
        }
        free(attrs);
        if (node->ns == LXB_NS_HTML && node->local_name == LXB_TAG_TEMPLATE) {
            line(depth + 1, "content", 7);
            children(lxb_dom_interface_node(lxb_html_interface_template(node)->content), depth + 2);
        } else {
            children(node, depth + 1);
        }
        break;
    }
    default:
        break;
    }
}

static void children(lxb_dom_node_t *parent, int depth) {
    for (lxb_dom_node_t *c = parent->first_child; c != NULL; c = c->next) node_out(c, depth);
}

int main(int argc, char **argv) {
    if (argc < 3) {
        fprintf(stderr, "usage: lexbor_cmp tokenize|parse|tags|tree FILE [ROUNDS]\n");
        return 2;
    }
    size_t n;
    unsigned char *data = slurp(argv[2], &n);
    int rounds = argc > 3 ? atoi(argv[3]) : 50;
    if (rounds < 1) rounds = 1;
    if (strcmp(argv[1], "tokenize") == 0) {
        double *each = malloc(rounds * sizeof *each);
        size_t per = 0;
        token_count = 0;
        tokenize_with(counted, data, n);
        per = token_count;
        double start = now();
        for (int r = 0; r < rounds; r++) {
            double one = now();
            token_count = 0;
            tokenize_with(counted, data, n);
            each[r] = now() - one;
        }
        report(n, per, "tokens", now() - start, rounds, each);
    } else if (strcmp(argv[1], "parse") == 0) {
        double *each = malloc(rounds * sizeof *each);
        size_t nodes = 0;
        {
            lxb_html_document_t *doc = lxb_html_document_create();
            if (lxb_html_document_parse(doc, data, n) != LXB_STATUS_OK) return 3;
            nodes = count_nodes(lxb_dom_interface_node(doc));
            lxb_html_document_destroy(doc);
        }
        double start = now();
        for (int r = 0; r < rounds; r++) {
            double one = now();
            lxb_html_document_t *doc = lxb_html_document_create();
            if (lxb_html_document_parse(doc, data, n) != LXB_STATUS_OK) return 3;
            lxb_html_document_destroy(doc);
            each[r] = now() - one;
        }
        report(n, nodes, "nodes", now() - start, rounds, each);
    } else if (strcmp(argv[1], "tags") == 0) {
        tokenize_with(tagged, data, n);
    } else if (strcmp(argv[1], "tree") == 0) {
        lxb_html_document_t *doc = lxb_html_document_create();
        if (lxb_html_document_parse(doc, data, n) != LXB_STATUS_OK) return 3;
        children(lxb_dom_interface_node(doc), 0);
    } else {
        return 2;
    }
    return 0;
}
