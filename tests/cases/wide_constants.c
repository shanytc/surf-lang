#include <stdio.h>
#include <stdint.h>
typedef unsigned long long U;
typedef long long I;

static void unsigned_ones(uint64_t x) {
    printf("%llu %llu\n", (U)(x / 2u), (U)(x % 2u));
    printf("%llu %llu\n", (U)(x / 3u), (U)(x % 3u));
    printf("%llu %llu\n", (U)(x / 5u), (U)(x % 5u));
    printf("%llu %llu\n", (U)(x / 7u), (U)(x % 7u));
    printf("%llu %llu\n", (U)(x / 10u), (U)(x % 10u));
    printf("%llu %llu\n", (U)(x / 12u), (U)(x % 12u));
    printf("%llu %llu\n", (U)(x / 100u), (U)(x % 100u));
    printf("%llu %llu\n", (U)(x / 641u), (U)(x % 641u));
    printf("%llu %llu\n", (U)(x / 1000u), (U)(x % 1000u));
    printf("%llu %llu\n", (U)(x / 1023u), (U)(x % 1023u));
    printf("%llu %llu\n", (U)(x / 4294967295u), (U)(x % 4294967295u));
    printf("%llu %llu\n", (U)(x / 4294967296u), (U)(x % 4294967296u));
    printf("%llu %llu\n", (U)(x / 4294967297u), (U)(x % 4294967297u));
    printf("%llu %llu\n", (U)(x / 5000000000u), (U)(x % 5000000000u));
    printf("%llu %llu\n", (U)(x / 1000000000000000000u), (U)(x % 1000000000000000000u));
    printf("%llu %llu\n", (U)(x / 9223372036854775807u), (U)(x % 9223372036854775807u));
    printf("%llu %llu\n", (U)(x / 9223372036854775808u), (U)(x % 9223372036854775808u));
    printf("%llu %llu\n", (U)(x / 9223372036854775809u), (U)(x % 9223372036854775809u));
    printf("%llu %llu\n", (U)(x / 18446744073709551615u), (U)(x % 18446744073709551615u));
    printf("%llu %llu %llu %s\n", (U)(x % 2097152), (U)(x / 1048575), (U)(x + 2), x > 1048576 ? "true" : "false");
}

static void signed_ones(int64_t x) {
    printf("%lld %lld\n", (I)(x / 1LL), (I)(x % 1LL));
    printf("%lld 0\n", (I)(0 - (uint64_t)x));
    printf("%lld %lld\n", (I)(x / 2LL), (I)(x % 2LL));
    printf("%lld %lld\n", (I)(x / -2LL), (I)(x % -2LL));
    printf("%lld %lld\n", (I)(x / 3LL), (I)(x % 3LL));
    printf("%lld %lld\n", (I)(x / -3LL), (I)(x % -3LL));
    printf("%lld %lld\n", (I)(x / 7LL), (I)(x % 7LL));
    printf("%lld %lld\n", (I)(x / -7LL), (I)(x % -7LL));
    printf("%lld %lld\n", (I)(x / 10LL), (I)(x % 10LL));
    printf("%lld %lld\n", (I)(x / 1000LL), (I)(x % 1000LL));
    printf("%lld %lld\n", (I)(x / -1000LL), (I)(x % -1000LL));
    printf("%lld %lld\n", (I)(x / 4294967296LL), (I)(x % 4294967296LL));
    printf("%lld %lld\n", (I)(x / -4294967297LL), (I)(x % -4294967297LL));
    printf("%lld %lld\n", (I)(x / 9223372036854775807LL), (I)(x % 9223372036854775807LL));
    printf("%lld %lld\n", (I)(x / -9223372036854775807LL), (I)(x % -9223372036854775807LL));
}

#define T(e) ((e) ? "true" : "false")
static void order(uint64_t a, uint64_t b) {
    int64_t x = (int64_t)a, y = (int64_t)b;
    printf("%s %s %s %s %s %s %s false\n", T(a < b), T(a <= b), T(a > b), T(a >= b), T(x < y), T(x >= y), T(a > 9223372036854775807u));
    printf("%llu %lld %llu %d %d\n", (U)(a >> 63), (I)(x >> 63), (U)(a << 1), (int)(uint32_t)(a > b ? a : b), (int)(uint32_t)(a ^ b));
}

static void edges(int64_t y) {
    uint64_t x = (uint64_t)y, big = 2147483648u;
    printf("%lld %lld %lld %lld\n", (I)(x + big), (I)(x + big), (I)(x - big), (I)(x - big));
    printf("%lld %lld %lld\n", (I)(1 - (x + big)), (I)(x + big - 1), (I)(x + big + 1));
    uint64_t v = x;
    for (int i = 0; i < 3; i++) {
        v += big;
        v ^= (uint64_t)i;
    }
    printf("%lld\n", (I)v);
}

int main(void) {
    uint64_t xs[] = {0, 1, 999, 2147483647u, 2147483648u, 4294967295u, 4294967296u, 1000000000000u, 9223372036854775807u, 9223372036854775808u, 18446744073709551614u, 18446744073709551615u};
    for (int i = 0; i < 12; i++) {
        unsigned_ones(xs[i]);
        signed_ones((int64_t)xs[i]);
        edges((int64_t)xs[i]);
        for (int j = 0; j < 12; j++) order(xs[i], xs[j]);
    }
    return 0;
}
