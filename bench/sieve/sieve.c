#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdbool.h>
#include <stdint.h>
#if VARIANT
#define N 50000000
#define ROUNDS 2
#else
#define N 5000000
#define ROUNDS 20
#endif

int main(void) {
    uint64_t total = 0;
    for (int round = 0; round < ROUNDS; round++) {
        bool *prime = malloc(N + 1);
        memset(prime, true, N + 1);
        for (int i = 2; i * i <= N; i++)
            if (prime[i])
                for (int j = i * i; j <= N; j += i) prime[j] = false;
        for (int i = 2; i <= N - round; i++)
            if (prime[i]) total += (uint64_t)i;
        free(prime);
    }
    printf("%llu\n", (unsigned long long)total);
    return 0;
}
