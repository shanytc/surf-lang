#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>
typedef int64_t i64;
typedef uint64_t u64;
static i64 sum_to(int *a, u64 n) { i64 s = 0; for (u64 i = 0; i < n; i++) s += a[i]; return s; }
static i64 sum_from(int *a, u64 from, u64 n) { i64 s = 0; u64 i = from; while (i <= n) { s += a[i] * 3; i++; } return s + (i64)i; }
static i64 by_step(int *a, u64 from, u64 n, u64 step) { u64 s = 0; u64 i = from; while (i < n) { s = s * 7 + a[i]; a[i] = 1; i += step; } return (i64)(s * 100 + i); }
static int mixed(int *a, int from, u64 n) { int s = 0, i = from; while (i < 0 || (u64)i < n) { s += a[i < 0 ? i + 100 : i]; i++; } return s * 1000 + i; }
static int beside(int *a, int *b, u64 n) { int s = 0; for (u64 i = 1; i < n - 1; i++) { b[i] = a[i - 1] + a[i] * 2 + a[i + 1]; s += b[i]; } return s; }
static int grid(int *g, u64 rows, u64 cols) { int s = 0; for (u64 r = 0; r < rows; r++) for (u64 c = 0; c < cols; c++) { g[r * cols + c] += (int)c; s += g[r * cols + c]; } return s; }
static double product(double *a, double *b, double *c, u64 n) {
    for (u64 i = 0; i < n; i++) for (u64 j = 0; j < n; j++) { double sum = 0; for (u64 k = 0; k < n; k++) sum += a[i * n + k] * b[k * n + j]; c[i * n + j] = sum; }
    double t = 0; for (int i = 0; i < 49; i++) t += c[i]; return t;
}
static int far_(int *a, u64 n) { int s = 0; u64 i = 0; while (i < n) { if (a[i] == 9) break; s += a[i]; i++; } return s * 100 + (int)i; }
static int signed_(int *a, i64 from, i64 n) { unsigned s = 0; i64 i = from; while (i < n) { s = s * 3 + a[i < 0 ? i + 100 : i]; i++; } return (int)(s * 10 + (unsigned)i); }
static int moving(int *a, u64 n) { int s = 0; u64 i = 0; while (i < n) { s += a[i]; if (a[i] % 5 == 0) n--; i++; } return s * 100 + (int)i; }
static int through(int *a) { u64 n = 12; int s = 0; u64 i = 0; while (i < n) { s += a[i]; if (a[i] == 3) n -= 2; i++; } return s * 100 + (int)i; }
static int jumping(int *a, u64 n) { int s = 0; u64 i = 0; while (i < n) { i++; if (i % 3 == 0) continue; s += a[i - 1]; } return s; }
static u64 strikes(u64 n) {
    char *m = malloc(n + 1); memset(m, 1, n + 1);
    for (u64 i = 2; i * i <= n; i++) if (m[i]) for (u64 j = i * i; j <= n; j += i) m[j] = 0;
    u64 c = 0; for (u64 k = 2; k <= n; k++) if (m[k]) c += k; free(m); return c;
}
#define L(x) (long long)(x)
int main(void) {
    int a[100], b[100] = {0}, g[60];
    for (int i = 0; i < 100; i++) a[i] = (i * 37) % 23 + 1;
    u64 n = 100;
    printf("%lld %lld %lld %lld\n", L(sum_to(a, n)), L(sum_to(a, 0)), L(sum_to(a, 1)), L(sum_to(a, 37)));
    printf("%lld %lld %lld\n", L(sum_from(a, 0, n - 1)), L(sum_from(a, 40, 39)), L(sum_from(a, 99, 99)));
    printf("%d %d %d %d\n", mixed(a, 0, n), mixed(a, 97, n), mixed(a, 100, n), mixed(a, -4, 0));
    int s = beside(a, b, n), b0 = b[0], b1 = b[1], b98 = b[98], b99 = b[99], s2 = beside(a, b, 2);
    printf("%d %d %d %d %d %d %d\n", s, b0, b1, b98, b99, s2, beside(a, b, 3));
    for (int i = 0; i < 60; i++) g[i] = 2;
    int g1 = grid(g, 6, 10), g2 = grid(g, 5, 7), g3 = grid(g, 0, 7), g4 = grid(g, 1, 60);
    printf("%d %d %d %d %d\n", g1, g2, g3, g4, g[59]);
    double x[49], y[49], z[49];
    for (int i = 0; i < 49; i++) { x[i] = i * 0.5; y[i] = 48 - i; z[i] = 0; }
    double t = product(x, y, z, 7);
    printf("%.1f %g %g\n", t, z[0], z[48]);
    a[60] = 9;
    printf("%d %d %d\n", far_(a, 100), far_(a, 5000000000u), far_(a, 0xffffffffffffffffu));
    printf("%d %d %d %d\n", signed_(a, 3, 11), signed_(a, 5, -7), signed_(a, -3, 4), signed_(a, 0, 0));
    printf("%d %d %d %d %d\n", moving(a, n), through(a), jumping(a, n), jumping(a, 1), jumping(a, 3));
    i64 p = by_step(a, 0, n, 7), q = by_step(a, 3, n, 100), r = by_step(a, 99, n, 1), v = by_step(a, 5, 5, 3);
    printf("%lld %lld %lld %lld %d\n", L(p), L(q), L(r), L(v), a[98]);
    printf("%llu %llu %llu\n", (unsigned long long)strikes(1000), (unsigned long long)strikes(2), (unsigned long long)strikes(400000));
}
