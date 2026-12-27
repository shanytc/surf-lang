#include <stdio.h>
#include <stdint.h>
int main(void) {
    static uint64_t edges[225];
    uint64_t parts[15] = {0, 1, 2, 3, 7, 10, 100, 65535, 65536, 1000000007, 2147483647, 2147483648u, 2147483649u, 4294967294u, 4294967295u};
    for (int h = 0; h < 15; h++) for (int l = 0; l < 15; l++) edges[h * 15 + l] = parts[h] << 32 | parts[l];
    uint64_t sum = 0, mix = 0;
    for (int i = 0; i < 225; i++) {
        uint64_t a = edges[i];
        for (int k = 0; k < 225; k++) {
            uint64_t b = edges[k];
            sum = sum * 31 + a * b;
            if (b != 0) {
                uint64_t q = a / b, r = a % b;
                mix = mix * 1000003 + q; mix = mix * 31 + r;
                int64_t c = (int64_t)a, d = (int64_t)b;
                if (d != -1) { mix = mix * 31 + (uint64_t)(c / d); mix = mix * 31 + (uint64_t)(c % d); }
            }
        }
        printf("%d %llu %llu\n", i, (unsigned long long)sum, (unsigned long long)mix);
    }
    uint64_t x = 88172645463325252ull;
    for (int i = 0; i < 200000; i++) {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17; uint64_t a = x >> (i % 7);
        x ^= x << 13; x ^= x >> 7; x ^= x << 17; uint64_t b = x >> (i % 64);
        if (b == 0) b = 1;
        mix = mix * 31 + a / b; mix = mix * 31 + a % b; mix ^= a * b;
    }
    printf("%llu\n", (unsigned long long)mix);
    return 0;
}
