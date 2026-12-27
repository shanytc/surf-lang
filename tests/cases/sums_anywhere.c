#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
typedef uint64_t u64; typedef uint32_t u32;
static u32 sum32(unsigned char *a, int n) { u32 s = 5, x; for (int i = 0; i < n; i++) { memcpy(&x, a + i * 4, 4); s += x; } return s; }
static u64 sum64(unsigned char *a, int n) { u64 s = 5, x; for (int i = 0; i < n; i++) { memcpy(&x, a + i * 8, 8); s += x; } return s; }
static u32 from_to(unsigned char *a, int from, int to) { u32 s = 0, x; for (int i = from; i < to; i++) { memcpy(&x, a + i * 4, 4); s += x; } return s; }
int main(void) {
    unsigned char *base = malloc(40000);
    memset(base, 0, 40000);
    for (int i = 0; i < 36000; i++) base[i] = (unsigned char)((i * 7919) % 251);
    int counts[] = {0, 1, 7, 31, 1000, 1023, 1024, 1025, 1048, 1055, 1056, 1057, 1063, 1064, 1088, 2047, 4096};
    u64 all = 0;
    for (int at = 0; at < 66; at++) {
        u64 row = 0;
        for (int k = 0; k < 17; k++) {
            int n = counts[k];
            row = row * 31 + sum32(base + at, n);
            row = row * 31 + sum64(base + at, n);
            row = row * 31 + from_to(base + at + 4000, -900, n);
            row = row * 31 + from_to(base + at, 3, n);
        }
        if (at % 6 == 0) printf("%d %llu\n", at, (unsigned long long)row);
        all = all * 1000003 + row;
    }
    printf("%llu\n", (unsigned long long)all);
    static int l[3000];
    u32 t = 0;
    for (int i = 0; i < 3000; i++) { l[i] = i * i - 70000; if (i % 37 == 0) { u32 s = 0; for (int k = 0; k <= i; k++) s += (u32)l[k]; t = t * 31 + s; } }
    printf("%d\n", (int)t);
    return 0;
}
