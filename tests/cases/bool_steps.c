#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int read(const uint8_t *p, int64_t *sums) {
    int many = 0;
    while (*p != 0) {
        int minus = *p == 45;
        if (minus) p++;
        int twice = *p == 43;
        if (twice) { p++; many -= 3; }
        uint32_t n = 0;
        int64_t far = 5000000000;
        while (*p != 32) { n = n * 10 + (*p - 48); p++; }
        int last = p[-1] == 55;
        if (last) far += 7;
        if (last) n += 1000000;
        p++;
        if (minus) n = -n;
        if (!twice) many++;
        sums[0] += (int32_t)n;
        sums[1] += far;
    }
    return many;
}

int main(void) {
    static uint8_t text[64];
    const char *from = "12 -7 +30 -+47 0 -0 999999 -2147483647 -1 7 ";
    int many = (int)strlen(from);
    memcpy(text, from, many);
    int64_t sums[2] = {0, 0};
    int got = read(text, sums);
    printf("%d %lld %lld\n", got, (long long)sums[0], (long long)sums[1]);
    static uint32_t counts[256];
    static uint64_t out[128];
    for (int i = 0; i < many; i++) counts[text[i]]++;
    for (int i = 0; i < many; i++) out[counts[text[i]]++] += i;
    uint64_t all = 0;
    for (int k = 0; k < 128; k++) all = all * 31 + out[k];
    printf("%llu\n", (unsigned long long)all);
    return 0;
}
