/* The C twin of half_rounds.sf */
#include <stdio.h>
typedef unsigned char u8; typedef signed char i8; typedef unsigned short u16; typedef short i16;
static __attribute__((noinline)) void u8_added(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)(a[i] + b[i]); } }
static __attribute__((noinline)) void u8_middle(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)((a[i] + b[i] + 1) >> 1); } }
static __attribute__((noinline)) void u8_mixed(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)((a[i] * 77 + b[i] * 179) >> 8); } }
static __attribute__((noinline)) void u8_limited(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < 20 ? (u8)20 : a[i] > 90 ? (u8)90 : a[i]; } }
static __attribute__((noinline)) void u8_copied(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void u8_filled(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)k; } }
static __attribute__((noinline)) void u8_turned(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)(k - a[i]); } }
static __attribute__((noinline)) void u8_flags(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < k ? (u8)1 : (u8)0; } }
static __attribute__((noinline)) void u8_other(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { if (a[i] < k) { c[i] = b[i]; } } }
static __attribute__((noinline)) void u8_twice(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)(a[i] + a[i]); d[i] = (u8)(b[i] ^ a[i]); } }
static __attribute__((noinline)) void u8_in_place(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)(c[i] + 3); } }
static __attribute__((noinline)) void u8_next(u8 *c, u8 *d, u8 *a, u8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u8)(a[i + 1] - b[i]); } }
static __attribute__((noinline)) int u8_sum(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int u8_sum_known(u8 *a, u8 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int u8_moved(u8 *a, u8 *b, int from, int n, int k) { int s = 5; for (int i = from; i < n; i++) { s += a[i] + k; } return s; }
static __attribute__((noinline)) int u8_products(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * b[i]; } return s; }
static __attribute__((noinline)) int u8_below(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int u8_below_known(u8 *a, u8 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int u8_same(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] == b[i]) { s++; } } return s; }
static __attribute__((noinline)) int u8_unlike(u8 *a, u8 *b, int from, int n, int k) { int s = 2; for (int i = from; i < n; i++) { if (a[i] != 0) { s++; } } return s; }
static __attribute__((noinline)) int u8_greatest(u8 *a, u8 *b, int from, int n, int k) { int s = -1000; for (int i = from; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u8_greatest_known(u8 *a, u8 *b, int k) { int s = -1000; for (int i = 0; i < 45; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u8_least(u8 *a, u8 *b, int from, int n, int k) { int s = 70000; for (int i = from; i < n; i++) { s = s < a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u8_apart(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { int e = a[i] - b[i]; s += e < 0 ? 0 - e : e; } return s; }
static __attribute__((noinline)) int u8_some(u8 *a, u8 *b, int from, int n, int k) { int s = 1; for (int i = from; i < n; i++) { if (a[i] > k) { s += b[i]; } } return s; }
static __attribute__((noinline)) int u8_taken(u8 *a, u8 *b, int from, int n, int k) { int s = 9; for (int i = from; i < n; i++) { s -= a[i]; } return s; }
static __attribute__((noinline)) int u8_squares(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * a[i]; } return s; }
static __attribute__((noinline)) int u8_both(u8 *a, u8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] < k ? a[i] : k; } return s; }
static __attribute__((noinline)) int u8_greatest_sum(u8 *a, u8 *b, int from, int n, int k) { int s = -9; for (int i = from; i < n; i++) { s = s > a[i] + b[i] ? s : a[i] + b[i]; } return s; }
static __attribute__((noinline)) int u8_all(u8 *a, u8 *b, int from, int n, int k) { int s = 0; int m = -500; int z = 0; for (int i = from; i < n; i++) { s += a[i]; m = m > a[i] ? m : a[i]; if (a[i] < k) { z++; } } return s * 31 + m * 7 + z; }
void u8_run() {
    u8 a[96]; u8 b[96]; u8 c[96]; u8 d[96]; unsigned h = 7;
    for (int way = 0; way < 2; way++) { int k = way == 0 ? 200 : 31;
    for (int i = 0; i < 96; i++) { int x = (i * 7919 + way * 31) % 251; a[i] = (u8)(x - 0); b[i] = i % 5 == 0 ? a[i] : (u8)(x * 3); }
    for (int n = 0; n < 71; n++) { for (int from = 0; from < 4; from += 3) {
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_added(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_middle(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_mixed(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_limited(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_copied(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_filled(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_turned(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_flags(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_other(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_twice(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_in_place(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u8)(i * 5); d[i] = (u8)i; }
        u8_next(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        h = h * 31 + (unsigned)u8_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_moved(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_products(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_below(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_same(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_unlike(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_greatest(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_least(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_apart(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_some(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_taken(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_squares(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_both(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_greatest_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_all(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u8_sum_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)u8_below_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)u8_greatest_known(&a[from], &b[2], k + n);
        if (n % 10 == 9) { printf("u8 %d %d %d %u\n", way, n, from, h); }
    } } }
}
static __attribute__((noinline)) void i8_added(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)(a[i] + b[i]); } }
static __attribute__((noinline)) void i8_middle(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)((a[i] + b[i] + 1) >> 1); } }
static __attribute__((noinline)) void i8_mixed(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)((a[i] * 77 + b[i] * 179) >> 8); } }
static __attribute__((noinline)) void i8_limited(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < 20 ? (i8)20 : a[i] > 90 ? (i8)90 : a[i]; } }
static __attribute__((noinline)) void i8_copied(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void i8_filled(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)k; } }
static __attribute__((noinline)) void i8_turned(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)(k - a[i]); } }
static __attribute__((noinline)) void i8_flags(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < k ? (i8)1 : (i8)0; } }
static __attribute__((noinline)) void i8_other(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { if (a[i] < k) { c[i] = b[i]; } } }
static __attribute__((noinline)) void i8_twice(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)(a[i] + a[i]); d[i] = (i8)(b[i] ^ a[i]); } }
static __attribute__((noinline)) void i8_in_place(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)(c[i] + 3); } }
static __attribute__((noinline)) void i8_next(i8 *c, i8 *d, i8 *a, i8 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i8)(a[i + 1] - b[i]); } }
static __attribute__((noinline)) int i8_sum(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int i8_sum_known(i8 *a, i8 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int i8_moved(i8 *a, i8 *b, int from, int n, int k) { int s = 5; for (int i = from; i < n; i++) { s += a[i] + k; } return s; }
static __attribute__((noinline)) int i8_products(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * b[i]; } return s; }
static __attribute__((noinline)) int i8_below(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int i8_below_known(i8 *a, i8 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int i8_same(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] == b[i]) { s++; } } return s; }
static __attribute__((noinline)) int i8_unlike(i8 *a, i8 *b, int from, int n, int k) { int s = 2; for (int i = from; i < n; i++) { if (a[i] != 0) { s++; } } return s; }
static __attribute__((noinline)) int i8_greatest(i8 *a, i8 *b, int from, int n, int k) { int s = -1000; for (int i = from; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i8_greatest_known(i8 *a, i8 *b, int k) { int s = -1000; for (int i = 0; i < 45; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i8_least(i8 *a, i8 *b, int from, int n, int k) { int s = 70000; for (int i = from; i < n; i++) { s = s < a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i8_apart(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { int e = a[i] - b[i]; s += e < 0 ? 0 - e : e; } return s; }
static __attribute__((noinline)) int i8_some(i8 *a, i8 *b, int from, int n, int k) { int s = 1; for (int i = from; i < n; i++) { if (a[i] > k) { s += b[i]; } } return s; }
static __attribute__((noinline)) int i8_taken(i8 *a, i8 *b, int from, int n, int k) { int s = 9; for (int i = from; i < n; i++) { s -= a[i]; } return s; }
static __attribute__((noinline)) int i8_squares(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * a[i]; } return s; }
static __attribute__((noinline)) int i8_both(i8 *a, i8 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] < k ? a[i] : k; } return s; }
static __attribute__((noinline)) int i8_greatest_sum(i8 *a, i8 *b, int from, int n, int k) { int s = -9; for (int i = from; i < n; i++) { s = s > a[i] + b[i] ? s : a[i] + b[i]; } return s; }
static __attribute__((noinline)) int i8_all(i8 *a, i8 *b, int from, int n, int k) { int s = 0; int m = -500; int z = 0; for (int i = from; i < n; i++) { s += a[i]; m = m > a[i] ? m : a[i]; if (a[i] < k) { z++; } } return s * 31 + m * 7 + z; }
void i8_run() {
    i8 a[96]; i8 b[96]; i8 c[96]; i8 d[96]; unsigned h = 7;
    for (int way = 0; way < 2; way++) { int k = way == 0 ? (0 - 7) : 31;
    for (int i = 0; i < 96; i++) { int x = (i * 7919 + way * 31) % 251; a[i] = (i8)(x - 128); b[i] = i % 5 == 0 ? a[i] : (i8)(x * 3); }
    for (int n = 0; n < 71; n++) { for (int from = 0; from < 4; from += 3) {
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_added(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_middle(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_mixed(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_limited(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_copied(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_filled(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_turned(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_flags(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_other(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_twice(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_in_place(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i8)(i * 5); d[i] = (i8)i; }
        i8_next(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        h = h * 31 + (unsigned)i8_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_moved(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_products(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_below(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_same(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_unlike(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_greatest(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_least(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_apart(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_some(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_taken(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_squares(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_both(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_greatest_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_all(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i8_sum_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)i8_below_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)i8_greatest_known(&a[from], &b[2], k + n);
        if (n % 10 == 9) { printf("i8 %d %d %d %u\n", way, n, from, h); }
    } } }
}
static __attribute__((noinline)) void u16_added(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)(a[i] + b[i]); } }
static __attribute__((noinline)) void u16_middle(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)((a[i] + b[i] + 1) >> 1); } }
static __attribute__((noinline)) void u16_mixed(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)((a[i] * 77 + b[i] * 179) >> 8); } }
static __attribute__((noinline)) void u16_limited(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < 20 ? (u16)20 : a[i] > 90 ? (u16)90 : a[i]; } }
static __attribute__((noinline)) void u16_copied(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void u16_filled(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)k; } }
static __attribute__((noinline)) void u16_turned(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)(k - a[i]); } }
static __attribute__((noinline)) void u16_flags(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < k ? (u16)1 : (u16)0; } }
static __attribute__((noinline)) void u16_other(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { if (a[i] < k) { c[i] = b[i]; } } }
static __attribute__((noinline)) void u16_twice(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)(a[i] + a[i]); d[i] = (u16)(b[i] ^ a[i]); } }
static __attribute__((noinline)) void u16_in_place(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)(c[i] + 3); } }
static __attribute__((noinline)) void u16_next(u16 *c, u16 *d, u16 *a, u16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (u16)(a[i + 1] - b[i]); } }
static __attribute__((noinline)) int u16_sum(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int u16_sum_known(u16 *a, u16 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int u16_moved(u16 *a, u16 *b, int from, int n, int k) { int s = 5; for (int i = from; i < n; i++) { s += a[i] + k; } return s; }
static __attribute__((noinline)) int u16_products(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * b[i]; } return s; }
static __attribute__((noinline)) int u16_below(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int u16_below_known(u16 *a, u16 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int u16_same(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] == b[i]) { s++; } } return s; }
static __attribute__((noinline)) int u16_unlike(u16 *a, u16 *b, int from, int n, int k) { int s = 2; for (int i = from; i < n; i++) { if (a[i] != 0) { s++; } } return s; }
static __attribute__((noinline)) int u16_greatest(u16 *a, u16 *b, int from, int n, int k) { int s = -1000; for (int i = from; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u16_greatest_known(u16 *a, u16 *b, int k) { int s = -1000; for (int i = 0; i < 45; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u16_least(u16 *a, u16 *b, int from, int n, int k) { int s = 70000; for (int i = from; i < n; i++) { s = s < a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int u16_apart(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { int e = a[i] - b[i]; s += e < 0 ? 0 - e : e; } return s; }
static __attribute__((noinline)) int u16_some(u16 *a, u16 *b, int from, int n, int k) { int s = 1; for (int i = from; i < n; i++) { if (a[i] > k) { s += b[i]; } } return s; }
static __attribute__((noinline)) int u16_taken(u16 *a, u16 *b, int from, int n, int k) { int s = 9; for (int i = from; i < n; i++) { s -= a[i]; } return s; }
static __attribute__((noinline)) int u16_squares(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * a[i]; } return s; }
static __attribute__((noinline)) int u16_both(u16 *a, u16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] < k ? a[i] : k; } return s; }
static __attribute__((noinline)) int u16_greatest_sum(u16 *a, u16 *b, int from, int n, int k) { int s = -9; for (int i = from; i < n; i++) { s = s > a[i] + b[i] ? s : a[i] + b[i]; } return s; }
static __attribute__((noinline)) int u16_all(u16 *a, u16 *b, int from, int n, int k) { int s = 0; int m = -500; int z = 0; for (int i = from; i < n; i++) { s += a[i]; m = m > a[i] ? m : a[i]; if (a[i] < k) { z++; } } return s * 31 + m * 7 + z; }
void u16_run() {
    u16 a[96]; u16 b[96]; u16 c[96]; u16 d[96]; unsigned h = 7;
    for (int way = 0; way < 2; way++) { int k = way == 0 ? 200 : 31;
    for (int i = 0; i < 96; i++) { int x = (i * 7919 + way * 31) % 64007; a[i] = (u16)(x - 0); b[i] = i % 5 == 0 ? a[i] : (u16)(x * 3); }
    for (int n = 0; n < 71; n++) { for (int from = 0; from < 4; from += 3) {
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_added(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_middle(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_mixed(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_limited(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_copied(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_filled(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_turned(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_flags(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_other(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_twice(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_in_place(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (u16)(i * 5); d[i] = (u16)i; }
        u16_next(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        h = h * 31 + (unsigned)u16_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_moved(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_products(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_below(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_same(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_unlike(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_greatest(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_least(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_apart(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_some(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_taken(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_squares(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_both(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_greatest_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_all(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)u16_sum_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)u16_below_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)u16_greatest_known(&a[from], &b[2], k + n);
        if (n % 10 == 9) { printf("u16 %d %d %d %u\n", way, n, from, h); }
    } } }
}
static __attribute__((noinline)) void i16_added(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)(a[i] + b[i]); } }
static __attribute__((noinline)) void i16_middle(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)((a[i] + b[i] + 1) >> 1); } }
static __attribute__((noinline)) void i16_mixed(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)((a[i] * 77 + b[i] * 179) >> 8); } }
static __attribute__((noinline)) void i16_limited(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < 20 ? (i16)20 : a[i] > 90 ? (i16)90 : a[i]; } }
static __attribute__((noinline)) void i16_copied(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i]; } }
static __attribute__((noinline)) void i16_filled(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)k; } }
static __attribute__((noinline)) void i16_turned(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)(k - a[i]); } }
static __attribute__((noinline)) void i16_flags(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = a[i] < k ? (i16)1 : (i16)0; } }
static __attribute__((noinline)) void i16_other(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { if (a[i] < k) { c[i] = b[i]; } } }
static __attribute__((noinline)) void i16_twice(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)(a[i] + a[i]); d[i] = (i16)(b[i] ^ a[i]); } }
static __attribute__((noinline)) void i16_in_place(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)(c[i] + 3); } }
static __attribute__((noinline)) void i16_next(i16 *c, i16 *d, i16 *a, i16 *b, int from, int n, int k) { for (int i = from; i < n; i++) { c[i] = (i16)(a[i + 1] - b[i]); } }
static __attribute__((noinline)) int i16_sum(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int i16_sum_known(i16 *a, i16 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { s += a[i]; } return s; }
static __attribute__((noinline)) int i16_moved(i16 *a, i16 *b, int from, int n, int k) { int s = 5; for (int i = from; i < n; i++) { s += a[i] + k; } return s; }
static __attribute__((noinline)) int i16_products(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * b[i]; } return s; }
static __attribute__((noinline)) int i16_below(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int i16_below_known(i16 *a, i16 *b, int k) { int s = 0; for (int i = 0; i < 45; i++) { if (a[i] < k) { s++; } } return s; }
static __attribute__((noinline)) int i16_same(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { if (a[i] == b[i]) { s++; } } return s; }
static __attribute__((noinline)) int i16_unlike(i16 *a, i16 *b, int from, int n, int k) { int s = 2; for (int i = from; i < n; i++) { if (a[i] != 0) { s++; } } return s; }
static __attribute__((noinline)) int i16_greatest(i16 *a, i16 *b, int from, int n, int k) { int s = -1000; for (int i = from; i < n; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i16_greatest_known(i16 *a, i16 *b, int k) { int s = -1000; for (int i = 0; i < 45; i++) { s = s > a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i16_least(i16 *a, i16 *b, int from, int n, int k) { int s = 70000; for (int i = from; i < n; i++) { s = s < a[i] ? s : a[i]; } return s; }
static __attribute__((noinline)) int i16_apart(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { int e = a[i] - b[i]; s += e < 0 ? 0 - e : e; } return s; }
static __attribute__((noinline)) int i16_some(i16 *a, i16 *b, int from, int n, int k) { int s = 1; for (int i = from; i < n; i++) { if (a[i] > k) { s += b[i]; } } return s; }
static __attribute__((noinline)) int i16_taken(i16 *a, i16 *b, int from, int n, int k) { int s = 9; for (int i = from; i < n; i++) { s -= a[i]; } return s; }
static __attribute__((noinline)) int i16_squares(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] * a[i]; } return s; }
static __attribute__((noinline)) int i16_both(i16 *a, i16 *b, int from, int n, int k) { int s = 0; for (int i = from; i < n; i++) { s += a[i] < k ? a[i] : k; } return s; }
static __attribute__((noinline)) int i16_greatest_sum(i16 *a, i16 *b, int from, int n, int k) { int s = -9; for (int i = from; i < n; i++) { s = s > a[i] + b[i] ? s : a[i] + b[i]; } return s; }
static __attribute__((noinline)) int i16_all(i16 *a, i16 *b, int from, int n, int k) { int s = 0; int m = -500; int z = 0; for (int i = from; i < n; i++) { s += a[i]; m = m > a[i] ? m : a[i]; if (a[i] < k) { z++; } } return s * 31 + m * 7 + z; }
void i16_run() {
    i16 a[96]; i16 b[96]; i16 c[96]; i16 d[96]; unsigned h = 7;
    for (int way = 0; way < 2; way++) { int k = way == 0 ? (0 - 7) : 31;
    for (int i = 0; i < 96; i++) { int x = (i * 7919 + way * 31) % 64007; a[i] = (i16)(x - 32000); b[i] = i % 5 == 0 ? a[i] : (i16)(x * 3); }
    for (int n = 0; n < 71; n++) { for (int from = 0; from < 4; from += 3) {
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_added(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_middle(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_mixed(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_limited(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_copied(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_filled(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_turned(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_flags(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_other(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_twice(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_in_place(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        for (int i = 0; i < 96; i++) { c[i] = (i16)(i * 5); d[i] = (i16)i; }
        i16_next(&c[1], &d[2], &a[3], &b[0], from, n, k); for (int i = 0; i < 96; i++) { h = h * 31 + (unsigned)((c[i] & 65535) * 3 + (d[i] & 65535)); }
        h = h * 31 + (unsigned)i16_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_moved(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_products(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_below(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_same(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_unlike(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_greatest(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_least(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_apart(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_some(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_taken(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_squares(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_both(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_greatest_sum(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_all(&a[1], &b[2], from, n, k);
        h = h * 31 + (unsigned)i16_sum_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)i16_below_known(&a[from], &b[2], k + n);
        h = h * 31 + (unsigned)i16_greatest_known(&a[from], &b[2], k + n);
        if (n % 10 == 9) { printf("i16 %d %d %d %u\n", way, n, from, h); }
    } } }
}
int main() {
    u8_run();
    i8_run();
    u16_run();
    i16_run();
    return 0;
}
