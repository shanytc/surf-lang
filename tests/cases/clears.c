#include <stdio.h>
#include <stdint.h>
#include <string.h>
static int64_t clear0(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint8_t before[6], a[256] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint8_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint8_t)(i * 2 + r);
        for (int i = 0; i < 256; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 256; i++) a[i] = (uint8_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 256] + (uint64_t)(int64_t)a[255];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear1(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint8_t before[6], a[272] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint8_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint8_t)(i * 2 + r);
        for (int i = 0; i < 272; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 272; i++) a[i] = (uint8_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 272] + (uint64_t)(int64_t)a[271];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear2(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint8_t before[6], a[288] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint8_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint8_t)(i * 2 + r);
        for (int i = 0; i < 288; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 288; i++) a[i] = (uint8_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 288] + (uint64_t)(int64_t)a[287];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear3(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint8_t before[6], a[300] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint8_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint8_t)(i * 2 + r);
        for (int i = 0; i < 300; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 300; i++) a[i] = (uint8_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 300] + (uint64_t)(int64_t)a[299];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear4(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint8_t before[6], a[319] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint8_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint8_t)(i * 2 + r);
        for (int i = 0; i < 319; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 319; i++) a[i] = (uint8_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 319] + (uint64_t)(int64_t)a[318];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear5(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int before[6], a[64] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int)(i * 2 + r);
        for (int i = 0; i < 64; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 64; i++) a[i] = (int)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 64] + (uint64_t)(int64_t)a[63];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear6(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int before[6], a[68] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int)(i * 2 + r);
        for (int i = 0; i < 68; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 68; i++) a[i] = (int)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 68] + (uint64_t)(int64_t)a[67];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear7(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int before[6], a[77] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int)(i * 2 + r);
        for (int i = 0; i < 77; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 77; i++) a[i] = (int)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 77] + (uint64_t)(int64_t)a[76];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear8(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int before[6], a[256] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int)(i * 2 + r);
        for (int i = 0; i < 256; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 256; i++) a[i] = (int)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 256] + (uint64_t)(int64_t)a[255];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear9(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int64_t before[6], a[33] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int64_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int64_t)(i * 2 + r);
        for (int i = 0; i < 33; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 33; i++) a[i] = (int64_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 33] + (uint64_t)(int64_t)a[32];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear10(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int64_t before[6], a[128] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int64_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int64_t)(i * 2 + r);
        for (int i = 0; i < 128; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 128; i++) a[i] = (int64_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 128] + (uint64_t)(int64_t)a[127];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear11(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        int64_t before[6], a[130] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (int64_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (int64_t)(i * 2 + r);
        for (int i = 0; i < 130; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 130; i++) a[i] = (int64_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 130] + (uint64_t)(int64_t)a[129];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear12(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        double before[6], a[34] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (double)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (double)(i * 2 + r);
        for (int i = 0; i < 34; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 34; i++) a[i] = (double)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 34] + (uint64_t)(int64_t)a[33];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear13(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        double before[6], a[513] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (double)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (double)(i * 2 + r);
        for (int i = 0; i < 513; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 513; i++) a[i] = (double)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 513] + (uint64_t)(int64_t)a[512];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static int64_t clear14(int n) {
    uint64_t total = 0;
    for (int r = 0; r < n; r++) {
        uint16_t before[6], a[1000] = {0}, after[6];
        for (int i = 0; i < 6; i++) before[i] = (uint16_t)(i + r);
        for (int i = 0; i < 6; i++) after[i] = (uint16_t)(i * 2 + r);
        for (int i = 0; i < 1000; i++) total += (uint64_t)((int64_t)a[i] * (i + 1));
        for (int i = 0; i < 1000; i++) a[i] = (uint16_t)(i % 100 + r);
        total = total * 3 + (uint64_t)(int64_t)a[r % 1000] + (uint64_t)(int64_t)a[999];
        for (int i = 0; i < 6; i++) total = total * 3 + (uint64_t)(int64_t)before[i] + (uint64_t)(int64_t)after[i];
    }
    return (int64_t)total;
}
static uint32_t hash0(const uint8_t *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint32_t)a[i]) * 16777619u;
    return h;
}
static uint32_t hash1(const uint16_t *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint32_t)a[i]) * 16777619u;
    return h;
}
static uint32_t hash2(const uint8_t *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h | (uint32_t)a[i]) * 16777619u;
    return h;
}
static uint32_t hash3(const uint16_t *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h | (uint32_t)a[i]) * 16777619u;
    return h;
}
static uint64_t hash4(const uint8_t *a, int n) {
    uint64_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint64_t)a[i]) * 1099511628211ull;
    return h;
}
static uint32_t hash5(const uint8_t *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h + (uint32_t)a[i]) * 16777619u;
    return h;
}
static uint32_t hash6(const int *a, int n) {
    uint32_t h = 2166136261u;
    for (int i = 0; i < n; i++) h = (h ^ (uint32_t)a[i]) * 16777619u;
    return h;
}
static int64_t wide_product(const int *a, const int *b, int n) {
    int64_t s = 0;
    for (int i = 0; i < n; i++) s += (int64_t)a[i] * b[i];
    return s;
}
int main(void) {
    printf("%lld\n", (long long)clear0(9));
    printf("%lld\n", (long long)clear1(9));
    printf("%lld\n", (long long)clear2(9));
    printf("%lld\n", (long long)clear3(9));
    printf("%lld\n", (long long)clear4(9));
    printf("%lld\n", (long long)clear5(9));
    printf("%lld\n", (long long)clear6(9));
    printf("%lld\n", (long long)clear7(9));
    printf("%lld\n", (long long)clear8(9));
    printf("%lld\n", (long long)clear9(9));
    printf("%lld\n", (long long)clear10(9));
    printf("%lld\n", (long long)clear11(9));
    printf("%lld\n", (long long)clear12(9));
    printf("%lld\n", (long long)clear13(9));
    printf("%lld\n", (long long)clear14(9));
    uint8_t bytes[40]; uint16_t shorts[40]; int ints[40], more[40];
    for (int i = 0; i < 40; i++) {
        bytes[i] = (uint8_t)(i * 7919 % 251);
        shorts[i] = (uint16_t)(i * 7919 % 65521);
        ints[i] = i * 7919 * 541 - 90000000;
        more[i] = 2000000000 - i * 104729 * 311;
    }
    for (int n = 0; n <= 40; n++) {
        printf("%u %u %u %u\n", hash0(bytes, n), hash1(shorts, n), hash2(bytes, n), hash3(shorts, n));
        printf("%llu %u %u %lld\n", (unsigned long long)hash4(bytes, n), hash5(bytes, n), hash6(ints, n), (long long)wide_product(ints, more, n));
    }
    return 0;
}
