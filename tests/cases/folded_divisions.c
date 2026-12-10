/* Divisions folded, and choices made with cmov (see folded_divisions.sf) */
#include <stdio.h>
#include <stdlib.h>

static int VALUES[10] = {0, 1, -1, 239, -239, 240, -240, 100000, -2147483647 - 1, 2147483647};

static int twice(int x) { return (x / 10) / 24; }
static int thrice(int x) { return ((x / 3) / 5) / 7; }
static int negative_first(int x) { return (x / -4) / 3; }
static int big(int x) { return (x / 65536) / 65536; }
/* x * 12288 can wrap around for x past 174762: not folded */
static int product(int x) { return (x * 12288) / 64; }
static int product_left(int x) { return (192 * x) / 3; }

static int pick(int n) { return n == 200 ? 9 : n % 9; }
static int pick_div(int a, int b) { return a < b ? a / 7 : b * 3 - 1; }
static int smaller(int a, int b) { return a > b ? b : a; }
static const unsigned char *name(int n) {
    const unsigned char *names = "zero one two";
    return n > 0 ? names + 5 : names;
}

int main(void) {
    int h = 0;
    for (int i = 0; i < 10; i++) {
        int v = VALUES[i];
        h = h * 31 + twice(v);
        h = h * 31 + thrice(v);
        h = h * 31 + negative_first(v);
        h = h * 31 + big(v);
        h = h * 31 + product(v);
        h = h * 31 + product_left(v);
        h = h * 31 + pick(v) + pick_div(v, i * 1000 - 3000) + smaller(v, i);
    }
    printf("%d\n", h);
    /* a counter's products: folded */
    int s = 0;
    for (int col = 0; col < 64; col++) s = s * 7 + (col * 3 * 4096) / 64 - (col * 2 * 4096 * 12 / 10) / 24;
    printf("%d %d %d %d\n", s, pick(200), pick(199), pick(-5));
    printf("%s %s\n", name(1), name(0));
    /* a pointer only read in a loop */
    int *a = malloc(400);
    for (int i = 0; i < 100; i++) a[i] = i * i - 50;
    int t = 0;
    for (int r = 0; r < 3; r++)
        for (int i = 0; i < 100; i++) t = t * 3 + a[i] + a[99 - i];
    printf("%d\n", t);
    free(a);
    return 0;
}
