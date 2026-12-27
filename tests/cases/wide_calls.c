// 64-bit numbers handed to functions and given back (see wide_calls.sf).
#include <stdio.h>
typedef unsigned long long u64;
typedef long long i64;
static u64 state = 88172645463325252ULL;
static u64 next(void) { state ^= state << 13; state ^= state >> 7; state ^= state << 17; return state; }
static u64 gcd(u64 a, u64 b) { return b == 0 ? a : gcd(b, a % b); }
static i64 swap_down(i64 a, i64 b, int n) { return n <= 0 ? a * 1000 + b : swap_down(b, a - 1, n - 1) + 1; }
static i64 many(u64 a, double x, i64 b, int c, u64 d, i64 e, double y, u64 f, int g, i64 h) {
    if (c > 90) return many(d, y, h, c - 1, a, b, x, f + 1, g, e);
    return (i64)a * 3 + b * 5 + c + (i64)d * 7 + e * 11 + (i64)f * 13 + g + h * 17 + (i64)(x * 10.0 + y);
}
static int collatz(u64 n) { int steps = 0; while (n != 1) { n = n % 2 == 0 ? n / 2 : n * 3 + 1; steps++; } return steps; }
static u64 kept(u64 n) { u64 was = n; n = (n + 5) * 2; return was * 100 + n; }
static i64 pick(int which, i64 a, i64 b) {
    switch (which) {
        case 0: return a;
        case 1: return b;
        case 2: return pick(1, b, a);
        case 3: return -9223372036854775807LL;
        default: return which % 2 == 0 ? a + b : a - b;
    }
}
static u64 change(u64 *p) { *p = *p * 3 + 1; return *p; }
static u64 pair(u64 a, u64 b) { return a * 1000003 + b; }
static u64 grown(u64 a, int n) { return n == 0 ? a + 1 : grown(a * 3, n - 1); }
static u64 mix(u64 a, int n) { return n == 0 ? a * 31 : mix(a + n, n - 1); }
static u64 through(u64 (*f)(u64, int), u64 x, int n) { u64 y = f(x, n); return y % 2 == 0 ? y : f(f(y, n + 1), 2); }
static i64 far_(i64 v, i64 by) { return v * 2 + by; }

int main(void) {
    u64 a = next(), b = next();
    printf("%llu %llu %llu\n", a, b, next() % 1000003);
    printf("%llu %llu %lld\n", gcd(1071 * 4294967296ULL, 462 * 4294967296ULL), gcd(a, b), swap_down(70000000000LL, -5, 9));
    printf("%lld\n", many(1, 2.5, -3, 93, 40000000000ULL, 5, 6.25, 7, 8, -9));
    printf("%d %d %d %llu\n", collatz(27), collatz(837799), collatz(1), kept(4000000000ULL));
    for (int w = 0; w < 6; w++) printf("%lld\n", pick(w, 5000000000LL, -7));
    // (arguments from the left, as Surf works them out)
    u64 x = 5, first = x, second = change(&x), third = pair(first, second);
    first = change(&x);
    printf("%llu %llu %llu\n", third, pair(first, x), x);
    printf("%llu\n", pair(pair(1, 2), pair(3, pair(4, 5))));
    i64 by = 10000000000LL;
    printf("%lld %lld %lld\n", by + 14, far_(3, by), far_(far_(1, by), by));
    printf("%llu %llu %llu %llu\n", through(grown, 7, 3), through(mix, 40000000001ULL, 5), mix(9, 9), grown(1, 20));
    printf("%lld %d %d\n", by, 99, 3);
    i64 sum = 0;
    u64 seen = 0;
    for (int i = 0; i < 5; i++) { sum += by * i; seen++; }
    sum -= 1; seen++;
    printf("%lld %llu\n", sum, seen * 1000 + (u64)sum);
    u64 l[6];
    for (int i = 0; i < 6; i++) l[i] = next() >> 40;
    i64 all = 0;
    int different = 0;
    for (int i = 0; i < 6; i++) {
        int before = 0, same = 0;
        for (int j = 0; j < 6; j++) { if (l[j] == l[i]) { same++; before += j < i; } }
        if (!before) { different++; all += (i64)l[i] * 3 - ((i64)l[i] * same - 1); }
    }
    printf("%llu %llu %d %lld\n", l[0], l[5], different, all);
    for (int t = 0; t < 4; t++) {
        i64 part = 0;
        for (i64 i = 1000 * t; i < 1000 * (t + 1); i++) part += i;
        printf("%lld%c", part, t < 3 ? ' ' : '\n');
    }
    return 0;
}
