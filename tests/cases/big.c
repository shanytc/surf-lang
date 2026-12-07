#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

typedef __int128 i128;
typedef unsigned __int128 u128;

static const char *truth(int value) { return value ? "true" : "false"; }

/* a 128-bit number's text (C's printf has none) */
static const char *show_u(u128 v) {
    static char outs[32][48];
    static int next;
    char *out = outs[next++ % 32] + 47;
    *out = 0;
    do {
        *--out = (char)('0' + (int)(v % 10));
        v /= 10;
    } while (v != 0);
    return out;
}
static const char *show_i(i128 v) {
    static char outs[32][50];
    static int next;
    char *out = outs[next++ % 32];
    if (v < 0) {
        snprintf(out, 50, "-%s", show_u(0 - (u128)v));
        return out;
    }
    return show_u((u128)v);
}

static u128 factorial(int n) {
    u128 result = 1;
    for (int i = 2; i <= n; i++) result *= (u128)i;
    return result;
}
#define U128(high, low) (((u128)(high) << 64) | (u128)(low))
static u128 mix(u128 h, u128 value) { return (h ^ value) * U128(0x1000000ull, 0x13Bull); }
static u128 upow(u128 base, int power) {
    u128 result = 1;
    while (power > 0) {
        if (power & 1) result *= base;
        base *= base;
        power >>= 1;
    }
    return result;
}

typedef struct { int owner; u128 coins; i128 debt; } Wallet;

int main(void) {
    i128 a = (i128)(U128(0x7FFFFFFFFFFFFFFFull, 0xFFFFFFFFFFFFFFFFull));
    i128 b = -5;
    u128 big = U128(0xFFFFFFFFFFFFFFFFull, 0xFFFFFFFFFFFFFFFFull);
    i128 c = (i128)10000000000ull * 10000000000ull;
    u128 d = 5;
    i128 e = -a;
    /* (a Wallet is 40 bytes in Surf on every system: its 128-bit fields are at multiples of 8) */
    printf("%s %s %s %s %s %s %d %d %d\n", show_i(a), show_i(b), show_u(big), show_i(c), show_u(d), show_i(e), 16, 16, 40);
    printf("%s %s %s %s %s %s %s %s %s\n", show_i(a + b), show_i(a - 1), show_i((i128)((u128)a + 1)), show_i(b * b), show_i((i128)((u128)c * (u128)c)), show_u(big + 1), show_u(big / 3),
           show_u(big % 1000000007), show_i((i128)((u128)e - 2)));
    printf("%s %s %s %s %s %s %s %s %s\n", show_i(c / 7), show_i(c % 7), show_i(-c / 7), show_i(-c % 7), show_i(a >> 100), show_i(b >> 1), show_u(d << 100), show_u(big >> 127),
           show_i(e >> 126));
    printf("%s %s %s %s %s %s %s %s %s\n", truth(a > b), truth(b < 0), truth(big > (u128)a), truth(1), truth(c == (i128)10000000000ull * 10000000000ull), show_i(a & 0xFF), show_u(~big),
           show_u(big ^ big), truth(0));

    int64_t x = -7;
    uint64_t y = 18446744073709551615ull;
    printf("%s %s %s %s %s %s %s %s %s %s\n", show_i((i128)x + (i128)y), show_i((i128)y - (i128)x), show_i((i128)x * (i128)y), show_i(-(i128)y), truth(1), show_i(a + x), show_i(c + (i128)y),
           show_i((i128)((u128)y * (u128)y)), show_u(d + y), truth(0));

    printf("%s %s %s %s %s %lld %d %llu\n", show_u(factorial(30)), show_u(factorial(34)), show_u(upow(2, 100)), show_i((i128)upow(3, 80)), show_i((i128)1e30), (long long)(int64_t)a,
           (uint8_t)big, (unsigned long long)(uint64_t)c);
    printf("%.1f %.6f %.6f %.1f\n", (double)c, (double)big / 1e30, (double)e / 1e30, (double)b);
    Wallet wallet = {1, factorial(25), -c};
    wallet.coins += wallet.coins;
    wallet.debt -= 1;
    printf("Wallet { owner: %d, coins: %s, debt: %s } %s %s\n", wallet.owner, show_u(wallet.coins), show_i(wallet.debt), truth(wallet.coins > (u128)c), truth(wallet.debt < b));
    u128 values[3] = {1, U128(1, 0), U128(0xFFFFFFFFFFFFFFFFull, 0xFFFFFFFFFFFFFFFFull)};
    u128 *p = &values[1];
    *p *= *p / 2;
    printf("[%s, %s, %s] %s %s\n", show_u(values[0]), show_u(values[1]), show_u(values[2]), show_u(*p), truth(p[1] - p[0] > 0));

    i128 total = 0;
    for (int i = 0; i < 3; i++) total += c;
    int count = 0;
    while (total) {
        total = total / 1000;
        count += 1;
    }
    printf("%s %d %s %s %s %s %s %s %s\n", show_i(total), count, show_i(a < b ? a : b), show_u(big > d ? big : d), show_i(b < 0 ? -b : b), show_i(e < 0 ? -e : e), truth(c != 0), truth(!c),
           truth(c && b));
    printf("%45s|%5s|%.1f\n", show_u(big), show_i(b), (double)c);

    u128 state = U128(4779848688256569744ull, 10568943403528093703ull);
    u128 h = U128(0x6c62272e07bb0142ull, 0x62b821756295c58dull);
    for (int round = 0; round < 400; round++) {
        state ^= state << 23;
        state ^= state >> 17;
        state ^= state << 26;
        u128 m = state;
        state ^= state << 23;
        state ^= state >> 17;
        state ^= state << 26;
        u128 n = state >> (round % 128);
        if (round % 7 == 0) m = m >> 70;
        i128 s = (i128)m;
        i128 t = (i128)n;
        if (round % 3 == 0) t = (i128)(0 - (u128)t);
        int shift = round % 128;
        h = mix(h, m + n);
        h = mix(h, m - n);
        h = mix(h, m * n);
        if (n != 0) {
            h = mix(h, m / n);
            h = mix(h, m % n);
        }
        h = mix(h, m << shift);
        h = mix(h, m >> shift);
        h = mix(h, (m & n) + (m | n) + (m ^ n) + ~m);
        h = mix(h, (u128)s + (u128)t);
        h = mix(h, (u128)s - (u128)t);
        h = mix(h, (u128)s * (u128)t);
        if (t != 0 && t != -1) {
            h = mix(h, (u128)(s / t));
            h = mix(h, (u128)(s % t));
        }
        h = mix(h, (u128)(s >> shift));
        h = mix(h, 0 - (u128)s);
        int bits = (m < n) + (m <= n) * 2 + (m == n) * 4 + (s < t) * 8 + (s >= t) * 16 + (s < 0 || (u128)s < n) * 32 + (t < 0 || m > (u128)t) * 64;
        h = mix(h, (u128)bits);
        double as_float = (double)m;
        h = mix(h, (u128)(as_float / 3.0));
        h = mix(h, (u128)(i128)((double)s / 7.0));
        h = mix(h, (u128)(uint64_t)((uint64_t)m + (uint64_t)(int64_t)s));
        if (round % 100 == 99) printf("%d %s\n", round + 1, show_u(h));
    }
    printf("%s %s\n", show_u(h), show_u(state));
    return 0;
}
