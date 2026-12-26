#include <stdio.h>
#include <string.h>
#include <math.h>

typedef unsigned long long u64;
typedef long long i64;
typedef unsigned int u32;

static u64 seed = 88172645463325252ull;

static u64 next(void) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return seed;
}

static u64 mix(u64 h, u64 x) { return (h ^ x) * 1099511628211ull; }

static u64 bits(double x) { u64 n; memcpy(&n, &x, 8); return n; }

/* C says nothing of a float past what the number can be: Surf's halves, each one's low 32 bits or 0 */
static u32 half(double x) { return x < 4294967296.0 ? (u32)x : 0; }
static u64 whole(double x) {
    double a = fabs(x), high = floor(a / 4294967296.0);
    u64 n = (u64)half(high) << 32 | half(a - high * 4294967296.0);
    return x < 0 ? 0 - n : n;
}

static void show(double x) {
    u64 u = whole(x);
    i64 i = (i64)whole(x);
    printf("%llu %lld", u, i);
    printf(" %llx %llx\n", bits((double)u), bits((double)i));
}

int main(void) {
    u64 h = 14695981039346656037ull;
    for (int round = 0; round < 200000; round++) {
        u64 x = next() >> (round & 63);
        i64 s = (i64)x;
        if (round & 64) s = (i64)(0 - (u64)s);
        h = mix(h, bits((double)x));
        h = mix(h, bits((double)s));
        h = mix(h, bits((double)(u32)x));
        h = mix(h, bits((double)(float)(double)x));
        double y = (double)s;
        h = mix(h, (u64)(i64)(y * 0.4375));
        double z = (double)x * 0.8125;
        h = mix(h, (u64)z);
    }
    printf("%llu\n", h);

    double edges[14] = {0.0, 0.99, 1.5, 4294967295.5, 4294967296.0, 9007199254740993.0, 9223372036854774784.0,
        9223372036854775808.0, 9223372036854777856.0, 18446744073709549568.0, 18446744073709551616.0, 1.0e25, 1.0e40, 1.0e300};
    for (int i = 0; i < 14; i++) {
        show(edges[i]);
        show(0.0 - edges[i]);
    }

    i64 total = 0;
    double sum = 0.0;
    for (int i = 0; i < 1000; i++) {
        i64 part = (i64)i * 12345678901ll;
        sum += (double)part;
        total += (i64)((double)part * 0.5);
    }
    printf("%lld %.1f\n", total, sum);
    return 0;
}
