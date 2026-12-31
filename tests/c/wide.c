/* gcc's `__int128`: arithmetic, conversions, in structs, arrays and globals, given to functions and back, by address too */
#include <stdint.h>
#include <stdio.h>
#include <string.h>

typedef __int128 i128;
typedef unsigned __int128 u128;
static i128 small = -5;
static u128 top = (u128)1 << 127, mixed = ((u128)0x0123456789ABCDEFull << 64) | 0xFEDCBA9876543210ull;
static i128 table[3] = {1, -1, (i128)1 << 100};
typedef struct { char c; i128 n; int after; } Holder;

static void show(const char *what, u128 v) { printf("%s %016llx%016llx\n", what, (unsigned long long)(v >> 64), (unsigned long long)v); }
static i128 sum(i128 a, int b, i128 c) { return a + b * c; }
static u128 product(uint64_t a, uint64_t b) { return (u128)a * b; }
static uint64_t high(uint64_t a, uint64_t b) { return (uint64_t)((u128)a * b >> 64); }

int main(void) {
    show("small", small); show("top", top); show("mixed", mixed);
    for (int i = 0; i < 3; i++) show("table", table[i]);
    volatile int64_t vx = -7; volatile uint64_t vy = 0xFFFFFFFFFFFFFFFFull; volatile int vn = 77;
    int64_t x = vx; uint64_t y = vy; int n = vn;
    i128 a = x, b = y; u128 c = x, d = y;
    show("a", a); show("b", b); show("c", c); show("d", d);
    show("+", a + b); show("-", a - b); show("*", a * b); show("/", b / a); show("%", b % a); show("u/", c / d); show("u%", c % d);
    show("&", c & d); show("|", a | b); show("^", c ^ d); show("~", ~a); show("neg", -b); show("<<", b << n); show(">>", c >> n); show("s>>", a >> n);
    printf("%d %d %d %d %d %d\n", a < b, c < d, a == (i128)c, !a, a ? 1 : 0, a > -8);
    show("sum", sum(a, 3, b)); show("product", product(y, y)); printf("%llu\n", (unsigned long long)high(y, 12345));
    i128 (*f)(i128, int, i128) = sum; u128 (*g)(uint64_t, uint64_t) = product;
    show("f", f(b, -2, a)); show("g", g(y, 3));
    Holder h[2] = {{1, 2, 3}, {4, -5, 6}};
    h[1].n *= 1000; h[0].n += h[1].n; h[0].n++; --h[1].n;
    show("h0", h[0].n); show("h1", h[1].n);
    printf("%d %d %d %d\n", (int)sizeof(i128), (int)sizeof(Holder), h[0].after, h[1].c);
    printf("%g %g %g\n", (double)a, (double)d, (double)(c >> 3));
    double big = 1e25; show("from", (i128)big); show("fromn", (i128)-big);
    i128 copy; memcpy(&copy, &h[1].n, sizeof copy); show("copy", copy);
    i128 *p = table + 1; show("p", *p++); show("p", *p); printf("%d\n", (int)(p - table));
    int count = 0; for (u128 k = d; k; k /= 10) count++;
    printf("%d %d %u\n", count, (int)(a + 1), (unsigned)(d >> 40));
    __int128_t s = 3; __uint128_t u = 4; show("names", s * u);
    return 0;
}
