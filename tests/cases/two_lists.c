#include <stdio.h>
typedef short i16; typedef long long i64; typedef unsigned long long u64; typedef unsigned char u8;
static void onto(int *c, int *a, int n) { for (int i = 0; i < n; i++) c[i] = (int)((unsigned)a[i] * 3u + 1u); }
static void ahead(int *c, int *a, int n) { for (int i = 0; i < n; i++) c[i + 1] = (int)((unsigned)a[i] * 3u + 1u); }
static void behind(int *c, int *a, int n) { for (int i = 0; i < n; i++) c[i] = a[i + 2] ^ 5; }
static void turned(int *c, int *a, int n) { for (int i = 0; i < n; i++) c[i] = (int)((unsigned)a[n - 1 - i] + 2u); }
static void three(i16 *c, i16 *a, i16 *b, int n) { for (int i = 0; i < n; i++) c[i] = (i16)(a[i] + b[i]); }
static void onto64(i64 *c, i64 *a, int n) { for (int i = 0; i < n; i++) c[i] = a[i] + 7; }
static void half(double *c, double *a, int n) { for (int i = 0; i < n; i++) c[i + 1] = a[i] * 0.5; }
static double most(double *a, int n, double from) { double s = from; for (int i = 0; i < n; i++) if (a[i] > s) s = a[i]; return s; }
static double least(double *a, int n, double from) { double s = from; for (int i = 0; i < n; i++) if (a[i] < s) s = a[i]; return s; }
static float most32(float *a, int n, float from) { float s = from; for (int i = 0; i < n; i++) if (s < a[i]) s = a[i]; return s; }
static void show(double x) { if (x != x) printf(" none"); else printf(" %.17g", x); }
typedef struct { int at[100]; u8 last; } Block;
static unsigned hash(int *xs) { unsigned h = 7; for (int i = 0; i < 340; i++) h = h * 31u + (unsigned)xs[i]; return h; }
static unsigned table(int n) { int t[256] = {0}; for (int i = 0; i < n; i++) t[i * 7 % 256] += i; unsigned h = (unsigned)n; for (int i = 0; i < 256; i++) h = h * 31u + (unsigned)t[i]; return h; }
static unsigned table2(int n) { u8 t[301] = {0}; for (int i = 0; i < n; i++) t[i * 7 % 301] += 3; unsigned h = (unsigned)n; for (int i = 0; i < 301; i++) h = h * 31u + t[i]; return h; }

int main(void) {
    static int a[340], c[340]; static i16 sa[340], sc[340]; static i64 la[340], lc[340]; static double fa[340], fc[340];
    for (int i = 0; i < 340; i++) {
        a[i] = i * 7919 % 1009; c[i] = i; sa[i] = (i16)(i * 91 % 700); sc[i] = (i16)i; la[i] = (i64)i * 5000000011LL; lc[i] = i;
        fa[i] = (double)i * 0.25 - 9.0; fc[i] = 1.0;
    }
    u64 h = 1;
    for (int n = 0; n < 150; n++) {
        onto(c, a, n); onto(c, c, n);
        ahead(c, a, n); ahead(c, c, n);
        behind(c, a, n); behind(c, c, n);
        turned(c, a, n); turned(c, c, n);
        three(sc, sa, sa, n); three(sc, sc, sa, n); three(sc, sa, sc, n);
        onto64(lc, la, n); onto64(lc, lc, n);
        half(fc, fa, n); half(fc, fc, n);
        h = h * 31 + (u64)(i64)(int)hash(c);
        u64 s = 0; for (int i = 0; i < 340; i++) s = s * 3 + (u64)((i64)sc[i] + lc[i] + (i64)(fc[i] * 1024.0));
        h = h * 31 + s;
    }
    printf("%llu\n", h);
    volatile double zero = 0.0; double nothing = zero, less = -nothing; volatile double big = 1e300; double huge = big, none = huge * huge - huge * huge;
    static double room[48]; static float small[48];
    double starts[6] = {nothing, less, none, -5.0, 5.0, -huge};
    static const int lens[6] = {0, 1, 5, 12, 40, 48};
    for (int way = 0; way < 7; way++) {
        for (int i = 0; i < 48; i++) {
            double x = -1.0 - i;
            if (way == 1 && i == 17) x = nothing;
            if (way == 1 && i == 30) x = less;
            if (way == 2 && i == 17) x = less;
            if (way == 2 && i == 30) x = nothing;
            if (way == 3 && i % 5 == 0) x = none;
            if (way == 4) x = none;
            if (way == 5) x = 2.0 + i;
            if (way == 6) x = i % 2 == 0 ? less : nothing;
            room[i] = x; small[i] = (float)x;
        }
        for (int k = 0; k < 6; k++) for (int j = 0; j < 6; j++) {
            int n = lens[j];
            show(most(room, n, starts[k])); show(1.0 / (most(room, n, starts[k]) + 0.001)); show(least(room, n, starts[k])); show(most32(small, n, (float)starts[k]));
        }
        printf("\n");
    }
    unsigned sum = 0;
    for (int n = 0; n < 9; n++) sum = sum * 31u + table(n * 40) + table2(n * 50);
    Block one; for (int i = 0; i < 100; i++) one.at[i] = i * i; one.last = 77;
    Block two = one; one.at[99] = 1; one.at[0] = 5; one.last = 3;
    for (int i = 0; i < 100; i++) sum = sum * 31u + (unsigned)(two.at[i] - one.at[i]);
    printf("%d %d\n", (int)sum, two.last);
    return 0;
}
