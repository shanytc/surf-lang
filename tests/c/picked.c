// 64-bit totals of some of an array's elements: how many, what they are, where they are.
#include <limits.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#define LOOPS(name, type) \
    static uint64_t count_##name(const type *p, int from, int n) { uint64_t t = 5; for (int i = from; i < n; i++) if (p[i]) t += 1; return t; } \
    static int64_t steps_##name(const type *p, int from, int n) { int64_t t = -5; for (int i = from; i < n; i++) if (p[i] != 3) t += 200; return t; } \
    static uint64_t places_##name(const type *p, int from, int n) { uint64_t t = 0; for (int i = from; i <= n; i++) if (p[i]) t += (uint64_t)i; return t; } \
    static int64_t places_over_##name(const type *p, int from, int n, int k) { int64_t t = 1; for (int i = from; i < n; i++) if (p[i] > k) t += i; return t; } \
    static int64_t sum_over_##name(const type *p, int from, int n, int k) { int64_t t = 0; for (int i = from; i < n; i++) if (p[i] > k) t += p[i]; return t; } \
    static int64_t sum_between_##name(const type *p, int from, int n, int a, int b) { int64_t t = 0; for (int i = from; i < n; i++) if (p[i] >= a && p[i] < b) t += p[i]; return t; } \
    static int64_t sum_not_##name(const type *p, int from, int n, int a) { long long t = 0; for (int i = from; i < n; i++) { type x = p[i]; if (!(x == a)) t += x; } return t; } \
    static int64_t sum_of_##name(const type *p, int from, int n) { long long t = 0; for (int i = from; i < n; i++) if (p[i] & 1) t += p[i] / 2; return t; } \
    static int64_t twice_##name(const type *p, int from, int n) { long long t = 0; for (int i = from; i < n; i++) t += p[i] & 63; return t; } \
    static void all_##name(const type *p, int from, int n) { \
        sum = sum * 31 + count_##name(p, from, n); sum = sum * 31 + steps_##name(p, from, n); sum = sum * 31 + places_##name(p, from, n - 1); \
        sum = sum * 31 + places_over_##name(p, from, n, 7); sum = sum * 31 + sum_over_##name(p, from, n, 2); sum = sum * 31 + sum_over_##name(p, from, n, -3); \
        sum = sum * 31 + sum_between_##name(p, from, n, -40, 90); sum = sum * 31 + sum_not_##name(p, from, n, 1); sum = sum * 31 + sum_of_##name(p, from, n); \
        sum = sum * 31 + twice_##name(p, from, n); \
    }

static uint64_t sum;
LOOPS(u8, uint8_t)
LOOPS(i8, int8_t)
LOOPS(flag, bool)
LOOPS(u16, uint16_t)
LOOPS(i16, int16_t)
LOOPS(i32, int)

static uint8_t a[5000];
static int8_t b[5000];
static bool c[5000];
static uint16_t d[5000];
static int16_t e[5000];
static int f[5000];

// (two conditions of two arrays, and one of another kind than what's added)
static uint64_t both(const uint8_t *x, const uint8_t *y, int n) { uint64_t t = 0; for (int i = 0; i < n; i++) if (x[i] < y[i] || y[i] == 9) t += y[i]; return t; }
static uint64_t flagged(const bool *x, const int *y, int n) { uint64_t t = 0; for (int i = 0; i < n; i++) if (x[i]) t += y[i]; return t; }
static uint64_t unsigned_of(const int *y, int n) { uint64_t t = 0; for (int i = 0; i < n; i++) if (y[i] > 5) t += (unsigned)y[i]; return t; }
static uint64_t unsigned_all(const int *y, int n) { uint64_t t = 0; for (int i = 0; i < n; i++) if (y[i] != 5) t += (unsigned)y[i]; return t; }
static long long back(const uint8_t *x, int n) { long long t = 0; for (int i = 0; i < n; i++) if (x[n - 1 - i]) t += i; return t; }
static long long back_sum(const uint8_t *x, int n) { long long t = 0; for (int i = 0; i < n; i++) if (x[n - 1 - i] > 4) t += x[n - 1 - i]; return t; }
static long long down(const uint8_t *x, int n) { long long t = 0; for (int i = n - 1; i >= 0; i--) if (x[i]) t += i; return t; }
static long long by_two(const uint8_t *x, int n) { long long t = 0; for (int i = 0; i < n; i += 2) if (x[i]) t += i; return t; }
static long long lines(const char *s, int n) { size_t t = 0; for (int i = 0; i < n; i++) if (s[i] == '\n') t++; return (long long)t; }

int main(void) {
    unsigned x = 99;
    for (int i = 0; i < 5000; i++) {
        x = x * 1664525u + 1013904223u;
        a[i] = (x >> 20) % 3 ? 0 : (uint8_t)(x >> 8);
        b[i] = (int8_t)(x >> 10);
        c[i] = (x >> 21) & 1;
        d[i] = (x >> 23) % 5 ? (uint16_t)(x >> 9) : 0;
        e[i] = (int16_t)(x >> 7);
        f[i] = (x >> 27) % 4 ? (int)x : 0;
    }
    for (int n = 0; n < 140; n++) for (int from = 0; from < 3; from++) { all_u8(a, from, n); all_i8(b, from, n); all_flag(c, from, n); all_u16(d, from, n); all_i16(e, from, n); all_i32(f, from, n); }
    printf("%llu\n", (unsigned long long)sum);
    all_u8(a, 0, 5000); all_i8(b, 0, 5000); all_flag(c, 0, 5000); all_u16(d, 0, 5000); all_i16(e, 0, 5000); all_i32(f, 0, 5000);
    printf("%llu\n", (unsigned long long)sum);
    // (places below 0, and near the greatest int)
    all_u8(a + 2500, -2500, 2500); all_i8(b + 2500, -700, 20); all_flag(c + 2500, -33, 1); all_u16(d + 2500, -2000, -1000); all_i16(e + 2500, -9, 90); all_i32(f + 2500, -2400, 2400);
    printf("%llu\n", (unsigned long long)sum);
    printf("%llu %llu\n", (unsigned long long)places_u8(a - (INT_MAX - 4990), INT_MAX - 4990, INT_MAX - 1), (unsigned long long)places_i32(f - (INT_MAX - 4990), INT_MAX - 4990, INT_MAX - 1));
    for (int i = 0; i < 5000; i++) f[i] = INT_MAX - (i & 3), d[i] = 65535, a[i] = 255, b[i] = -128, e[i] = -32768;
    printf("%lld %lld %lld %lld %lld\n", (long long)sum_over_i32(f, 0, 5000, 0), (long long)sum_over_u16(d, 0, 5000, 0), (long long)sum_over_u8(a, 0, 5000, 0), (long long)sum_over_i8(b, 0, 5000, -200), (long long)sum_over_i16(e, 0, 5000, -40000));
    for (int i = 0; i < 5000; i++) f[i] = INT_MIN + (i & 3), a[i] = (uint8_t)(i * 7), c[i] = i % 3 == 0;
    printf("%lld\n", (long long)sum_over_i32(f, 0, 5000, INT_MIN));
    printf("%llu %llu %llu %llu\n", (unsigned long long)both(a, a + 1, 4000), (unsigned long long)flagged(c, f, 4001), (unsigned long long)unsigned_of(f, 4002), (unsigned long long)unsigned_all(f, 4003));
    printf("%lld %lld %lld %lld\n", back(a, 999), back_sum(a, 1001), down(a, 777), by_two(a, 801));
    static char text[300];
    for (int i = 0; i < 299; i++) text[i] = i % 17 ? 'a' : '\n';
    printf("%lld %lld\n", lines(text, 299), lines(text + 1, 31));
    return 0;
}
