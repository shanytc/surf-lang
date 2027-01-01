// Blocks made bigger and smaller far past a megabyte: more of them than have addresses to themselves, side by side
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MANY 40
static unsigned char *block[MANY];
static size_t size[MANY];
static int wrong, moved;

// (a byte in each page, and the last)
static unsigned char mark(int i, size_t at) { return (unsigned char)(i * 31 + (at >> 12) * 7 + 1); }
static void write(int i, size_t first) { for (size_t at = (first + 4095) & ~(size_t)4095; at < size[i]; at += 4096) block[i][at] = mark(i, at); }
static void check(int i, size_t n) { for (size_t at = 0; at < n; at += 4096) wrong += block[i][at] != mark(i, at); }
static void as(int i, size_t n) {
    size_t had = size[i];
    unsigned char *p = realloc(block[i], n);
    if (!p) { puts("no memory"); exit(1); }
    wrong += ((size_t)p & 15) != 0;
    block[i] = p;
    size[i] = n;
    check(i, had < n ? had : n);
    if (n > had) write(i, had);
    p[n - 1] = p[n - 1];
}

int main(void) {
    for (int i = 0; i < MANY; i++) { block[i] = malloc(size[i] = 1000 + i * 300); write(i, 0); }
    for (size_t n = 50000; n < 2500000; n = n * 3 / 2) for (int i = 0; i < MANY; i++) as(i, n + i * 1001);
    printf("grown: %d wrong\n", wrong);
    // (one a little at a time, one much smaller and back, one to nothing)
    for (int k = 0; k < 2000; k++) as(0, size[0] + 1500);
    as(1, 100000000);
    as(1, 5000);
    as(1, 3000000);
    as(2, 200);
    for (int i = 3; i < 20; i++) { check(i, size[i]); free(block[i]); block[i] = NULL; size[i] = 0; }
    for (int i = 3; i < 20; i++) { block[i] = malloc(size[i] = 700000); write(i, 0); as(i, 1900000); as(i, 2900000); }
    // (new memory of a block that was given back and made again is 0 or what was written: nothing's said of it)
    for (int i = 0; i < MANY; i++) { check(i, size[i]); free(block[i]); }
    // (big from the start, then bigger)
    block[0] = malloc(size[0] = 30000000); write(0, 0);
    as(0, 45000000);
    as(0, 60000001);
    check(0, size[0]);
    free(realloc(block[0], 90000000));
    char *text = NULL;
    size_t n = 0, room = 0;
    for (int i = 0; i < 3000000; i++) {
        if (n == room) text = realloc(text, room = room ? room * 2 : 16);
        text[n++] = (char)('a' + i % 26);
    }
    size_t sum = 0;
    for (size_t i = 0; i < n; i++) sum = sum * 31 + (unsigned char)text[i];
    free(text);
    printf("all: %d wrong, %zu %zu\n", wrong, n, sum);
    return 0;
}
