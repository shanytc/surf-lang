#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#if VARIANT
#define N 200000
#define ROUNDS 20
#else
#define N 4000000
#define ROUNDS 1
#endif

static void sift(uint64_t *a, int start, int end) {
    int root = start;
    uint64_t value = a[root];
    for (;;) {
        int child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 < end && a[child] < a[child + 1]) child++;
        if (a[child] <= value) break;
        a[root] = a[child];
        root = child;
    }
    a[root] = value;
}

int main(void) {
    uint64_t x = 88172645463325252u, hash = 0;
    for (int round = 0; round < ROUNDS; round++) {
        uint64_t *a = malloc(N * sizeof *a);
        for (int i = 0; i < N; i++) {
            x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            a[i] = x;
        }
        for (int i = N / 2 - 1; i >= 0; i--) sift(a, i, N);
        for (int end = N - 1; end > 0; end--) {
            uint64_t top = a[0];
            a[0] = a[end];
            a[end] = top;
            sift(a, 0, end);
        }
        for (int i = 0; i < N; i++) hash = hash * 31 + a[i];
        free(a);
    }
    printf("%llu\n", (unsigned long long)hash);
    return 0;
}
