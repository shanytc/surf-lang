#include <stdio.h>
#include <stdint.h>

static uint64_t seed = 88172645463325252ull;
static uint32_t next(void) {
    seed ^= seed << 13;
    seed ^= seed >> 7;
    seed ^= seed << 17;
    return (uint32_t)(seed >> 11);
}

static uint32_t mix(uint32_t h, uint32_t x) { return (h ^ x) * 16777619u; }

static uint32_t by_numbers(uint32_t x) {
    static const uint32_t d[] = {1u, 2u, 3u, 5u, 6u, 7u, 10u, 11u, 19u, 100u, 641u, 1000u, 65535u, 65537u, 1000000007u, 2147483647u, 2147483648u, 2147483649u, 4294967291u, 4294967295u};
    uint32_t h = 2166136261u;
    for (unsigned i = 0; i < sizeof d / sizeof *d; i++) {
        h = mix(h, x / d[i]);
        h = mix(h, x % d[i]);
    }
    return h;
}

static int digits(uint32_t n) {
    int many = 0, sum = 0;
    do {
        sum = (int)((unsigned)sum * 3 + n % 10);
        n /= 10;
        many++;
    } while (n);
    return sum * 16 + many;
}

int main(void) {
    static const uint32_t edges[14] = {0, 1, 2, 9, 10, 11, 65535, 65536, 2147483646, 2147483647, 2147483648u, 2147483649u, 4294967294u, 4294967295u};
    for (int i = 0; i < 14; i++) {
        uint32_t x = edges[i];
        printf("%u %u %d", x, by_numbers(x), digits(x));
        for (int k = 0; k < 14; k++)
            if (edges[k]) printf(" %u,%u", x / edges[k], x % edges[k]);
        printf("\n");
    }
    uint32_t h = 1;
    int table[7] = {0};
    for (int i = 0; i < 200000; i++) {
        uint32_t x = next();
        uint32_t y = next();
        uint32_t d = y >> (next() & 31);
        h = mix(h, by_numbers(x));
        h = mix(h, (uint32_t)digits(x));
        if (d) { h = mix(h, x / d); h = mix(h, x % d); }
        table[x % 7]++;
    }
    printf("%u\n", h);
    for (int i = 0; i < 7; i++) printf("%d ", table[i]);
    printf("\n");
    return 0;
}
