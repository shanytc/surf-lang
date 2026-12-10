/* Stores nothing reads, blocks that do the same, a small function put in place (see dead_stores.sf) */
#include <stdio.h>

typedef struct { int state; } Random;
typedef struct { int a, b, c; } Three;

static Random random_new(int seed) { Random r = {seed % 65537}; return r; }
static int below(Random *r, int limit) {
    r->state = (r->state * 75 + 74) % 65537;
    return r->state % limit;
}
static Three three(int x) { Three t = {x, x * 2, x / 3}; return t; }
static int peek(const int *p) { return *p; }

static int bit(int shape, int row, int col) { return (shape >> (15 - row * 4 - col)) & 1; }
/* calls only `bit`: `bit` goes in, and `count` calls nothing */
static int count(int shape, int x, int y) {
    int n = 0;
    for (int row = 0; row < 4; row++)
        for (int col = 0; col < 4; col++) {
            if (!bit(shape, row, col)) continue;
            if (x + col < 0 || x + col >= 10) return 0;
            if (y + row >= 20) return 0;
            n++;
        }
    return n;
}

int main(void) {
    Random rng = random_new(12345);
    int a = below(&rng, 100), b = below(&rng, 100);
    Three t = three(a + b);
    int s = t.a + t.b * 3 + t.c * 7;
    /* written, read through a pointer, written again */
    int v = 5;
    int *p = &v;
    v = 6;
    int seen = *p;
    v = 7;
    /* written, read by a function, written again */
    int w = 1;
    w = 2;
    int got = peek(&w);
    w = 3;
    /* written, divided, written again: the first store goes */
    int q = 0;
    q = 1;
    int d = (a * 31 + b) % 97;
    q = d + 1;
    printf("%d %d %d %d %d %d %d %d %d %d\n", a, b, s, seen, v, got, w, q, d, rng.state);
    int total = 0;
    for (int shape = 0; shape < 65536; shape += 257)
        for (int x = -2; x < 11; x += 3)
            total = total * 7 + count(shape, x, x * 2 - 3);
    printf("%d %d %d\n", total, count(0xFFFF, 0, 0), count(0x8000, 9, 19));
    return 0;
}
