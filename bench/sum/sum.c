#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#if VARIANT
typedef uint64_t NUMBER;
#else
typedef uint32_t NUMBER;
#endif
#define N 100000
#define ROUNDS 100000

static NUMBER sum(const NUMBER *a, int n) {
    NUMBER s = 0;
    for (int i = 0; i < n; i++) s += a[i];
    return s;
}

int main(void) {
    NUMBER *a = malloc(N * sizeof *a), total = 0;
    uint64_t x = 88172645463325252u;
    for (int i = 0; i < N; i++) {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        a[i] = (NUMBER)x;
    }
    for (int round = 0; round < ROUNDS; round++) {
        a[round % N] = (NUMBER)round;
        total = total * 3 + sum(a, N);
    }
    printf("%llu\n", (unsigned long long)total);
    free(a);
    return 0;
}
