// md4c (https://github.com/mity/md4c) in a program like markdown.sf's: built with md4c.c, md4c-html.c and entity.c.
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "md4c-html.h"

typedef struct { char *at; size_t n, room; } Bytes;

static void need(Bytes *b, size_t more) {
    if (b->n + more > b->room) {
        b->room = b->room * 2 > b->n + more + 256 ? b->room * 2 : b->n + more + 256;
        b->at = realloc(b->at, b->room);
    }
}

static void add(const MD_CHAR *text, MD_SIZE size, void *to) {
    Bytes *b = to;
    need(b, size);
    memcpy(b->at + b->n, text, size);
    b->n += size;
}

int main(void) {
    FILE *file = fopen(getenv("MARKDOWN"), "rb");
    if (!file) return 1;
    Bytes input = {0}, html = {0};
    for (;;) {
        need(&input, 1 << 20);
        size_t got = fread(input.at + input.n, 1, 1 << 20, file);
        if (!got) break;
        input.n += got;
    }
    fclose(file);
    md_html(input.at, (MD_SIZE)input.n, add, &html, MD_DIALECT_COMMONMARK, MD_HTML_FLAG_XHTML);
    FILE *to = fopen(getenv("HTML"), "wb");
    fwrite(html.at, 1, html.n, to);
    fclose(to);
    return 0;
}
