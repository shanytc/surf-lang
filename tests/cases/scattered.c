#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef unsigned short u16;
typedef unsigned int u32;
typedef unsigned long long u64;

static u64 x = 88172645463325252ull;
static u64 next(void) { x ^= x << 13; x ^= x >> 7; x ^= x << 17; return x; }

static void sort64(u64 *v, u64 *spare, int many, u32 *counts) {
    for (int shift = 0; shift < 64; shift += 16) {
        memset(counts, 0, 65536 * 4);
        for (int i = 0; i < many; i++) counts[(v[i] >> shift) & 65535]++;
        u32 at = 0;
        for (int d = 0; d < 65536; d++) { u32 n = counts[d]; counts[d] = at; at += n; }
        for (int i = 0; i < many; i++) spare[counts[(v[i] >> shift) & 65535]++] = v[i];
        u64 *t = v; v = spare; spare = t;
    }
}
static void sort32(u32 *v, int *tags, u32 *spare, int *moved, int many, int *counts) {
    for (int shift = 0; shift < 24; shift += 12) {
        memset(counts, 0, 4096 * 4);
        for (int i = 0; i < many; i++) counts[(v[i] >> shift) & 4095]++;
        int at = 0;
        for (int d = 0; d < 4096; d++) { int n = counts[d]; counts[d] = at; at += n; }
        for (int i = 0; i < many; i++) {
            u32 d = (v[i] >> shift) & 4095;
            spare[counts[d]] = v[i];
            moved[counts[d]] = tags[i];
            counts[d]++;
        }
        u32 *t = v; v = spare; spare = t;
        int *u = tags; tags = moved; moved = u;
    }
}
static int followed(u16 *keys, int many, int *last, int *before) {
    memset(last, 0, 65536 * 4);
    for (int i = 0; i < many; i++) { int k = keys[i]; before[last[k]] = i; last[k] = i; }
    int sum = 0;
    for (int i = 0; i < many; i++) sum = sum * 31 + before[i];
    return sum;
}

int main(void) {
    int most = 140000;
    u64 *v = malloc(most * 8), *spare = malloc(most * 8);
    u32 *counts = malloc(65536 * 4), *w = malloc(most * 4), *w2 = malloc(most * 4);
    int *tags = malloc(most * 4), *tags2 = malloc(most * 4);
    u16 *keys = malloc(most * 2);
    int sizes[] = {0, 1, 63, 64, 65, 1000, 65535, 65536, 65537, 65600, 140000};
    for (int k = 0; k < 11; k++) {
        int many = sizes[k];
        for (int i = 0; i < many; i++) {
            v[i] = next();
            w[i] = (u32)(next() & 0xFFFFFF);
            tags[i] = i;
            keys[i] = (u16)(next() >> 40);
        }
        sort64(v, spare, many, counts);
        u64 sum = 0, both = 0;
        int wrong = 0;
        for (int i = 0; i < many; i++) { sum = sum * 31 + v[i]; if (i > 0 && v[i] < v[i - 1]) wrong++; }
        sort32(w, tags, w2, tags2, many, (int *)counts);
        for (int i = 0; i < many; i++) {
            both = both * 31 + w[i];
            both = both * 31 + tags[i];
            if (i > 0 && w[i] < w[i - 1]) wrong++;
        }
        for (int i = 0; i < many; i++) tags2[i] = 0;
        printf("%d %d %llu %llu %d\n", many, wrong, sum, both, followed(keys, many, (int *)counts, tags2));
    }
    return 0;
}
