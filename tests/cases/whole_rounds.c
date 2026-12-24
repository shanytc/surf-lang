#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
static uint8_t data[4096];
static int words[2048];
#define COUNT(name, op) static int name(uint8_t b) { int n = 0; for (int i = 0; i < 4096; i++) n += data[i] op b; return n; }
COUNT(below, <) COUNT(above, >) COUNT(most, <=) COUNT(least, >=) COUNT(same, ==)
#define ORDER(name, T) static int name(const void *p, const void *q) { T a = *(const T *)p, b = *(const T *)q; return (a > b) - (a < b); }
ORDER(oa, int) ORDER(ob, uint32_t) ORDER(oc, int64_t) ORDER(od, uint64_t)
static int a[3000]; static uint32_t b[3000]; static int64_t c[3000]; static uint64_t d[3000];
int main(void) {
    uint64_t x = 88172645463325252ull;
    int sizes[] = {0, 1, 2, 40, 41, 64, 65, 400, 3000};
    for (int s = 0; s < 9; s++) {
        int n = sizes[s];
        for (int kind = 0; kind < 6; kind++) {
            for (int i = 0; i < n; i++) {
                x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                uint64_t v = x;
                if (kind == 1) v = x % 7;
                if (kind == 2) v = (x % 5) << 40 | (x % 1000);
                if (kind == 3) v = (uint64_t)(n - i);
                if (kind == 4) v = (x % 20) - 10;
                if (kind == 5) v = (x % 3) << 61 | (uint64_t)(n - i);
                a[i] = (int)v; b[i] = (uint32_t)v; c[i] = (int64_t)v; d[i] = v;
            }
            qsort(a, n, sizeof *a, oa); qsort(b, n, sizeof *b, ob); qsort(c, n, sizeof *c, oc); qsort(d, n, sizeof *d, od);
            uint64_t h = 0;
            for (int i = 0; i < n; i++) {
                h = h * 31 + (uint32_t)a[i];
                h = h * 31 + b[i];
                h = h * 31 + (uint64_t)c[i];
                h = h * 31 + d[i];
            }
            printf("%d %d %d\n", kind, (int)(h >> 32), (int)h);
        }
    }
    int e[60];
    for (int i = 0; i < 60; i++) e[i] = (i * 37) % 60 - 30;
    qsort(e, 60, sizeof *e, oa);
    printf("%d %d %d\n", e[0], e[30], e[59]);
    for (int i = 0; i < 4096; i++) data[i] = (uint8_t)(i * 7 + i / 13);
    for (int k = 0; k < 256; k++) printf("%d %d %d %d %d\n", below(k), above(k), most(k), least(k), same(k));
    int f = 0;
    for (int i = 0; i < 4091; i++) f += (data[i] > 200) + (data[i] <= 9);
    printf("%d\n", f);
    uint32_t w[2048];
    for (int i = 0; i < 2048; i++) w[i] = (uint32_t)i * 1000003u;
    uint32_t s = 5; int m = -2147483647;
    for (int i = 0; i < 2048; i++) { s += w[i]; if ((int)w[i] > m) m = (int)w[i]; }
    printf("%d %d %d\n", (int)s, m, 2048 * 21);
    (void)words;
    return 0;
}
