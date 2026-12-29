#include <stdio.h>
#include <stdlib.h>

typedef unsigned long long u64;

static u64 next(u64 *x) { *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; return *x; }
static int less(const void *a, const void *b) { u64 x = *(const u64 *)a, y = *(const u64 *)b; return x < y ? -1 : x > y; }

static void listed(int many, u64 seed) {
    u64 x = seed, sum = 0, *xs = malloc(many * sizeof(u64));
    for (int i = 0; i < many; i++) xs[i] = next(&x) >> 20;
    for (int i = 0; i < many; i++) sum = sum * 31 + xs[i];
    qsort(xs, many, sizeof(u64), less);
    printf("%d %llu %llu %llu 0\n", many, sum, xs[0], xs[many - 1]);
    free(xs);
}

int main(void) {
    listed(270000, 88172645463325252ULL);
    listed(530000, 42);

    u64 *m = malloc(200000 * sizeof(u64)), x = 7, sum = 0;
    char *in = calloc(200000, 1);
    int count = 0;
    for (int i = 0; i < 160000; i++) {
        u64 k = next(&x) % 200000;
        count += !in[k];
        in[k] = 1;
        m[k] = i;
    }
    for (int k = 0; k < 200000; k++) sum += (in[k] ? m[k] : 1) * (k + 1ULL);
    printf("%d %llu\n", count, sum);

    /* the set: 1, and 0, 3, 6, .. below 810,000 */
    int there = 0;
    for (int i = 0; i < 270000; i++) there += i == 1 || i % 3 == 0;
    printf("270001 %d\n", there);
    return 0;
}
