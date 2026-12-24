#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <inttypes.h>
#include <stdbool.h>

static uint64_t strike(int n) {
    bool *prime = malloc((size_t)n + 1);
    for (int i = 0; i <= n; i++) prime[i] = true;
    for (int i = 2; i * i <= n; i++)
        if (prime[i]) for (int j = i * i; j <= n; j += i) prime[j] = false;
    uint64_t sum = 0;
    for (int i = 2; i <= n; i++) if (prime[i]) sum += (uint64_t)i;
    free(prime);
    return sum;
}

static void shift(int *xs, int n, int by) { for (int i = by; i < n; i++) xs[i - by] = xs[i] + 1; }

static void beside(int64_t *xs, int64_t *ys, int n) {
    for (int i = 0; i < n; i++) xs[i] += ys[i];
    for (int i = 1; i <= n - 1; i++) xs[i] = xs[i - 1] + ys[i];
}

static int after(int *xs, int *ys, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) { xs[i] = 14; s += ys[i]; }
    return s;
}

static int count(int *xs, int start, int step, int last) {
    int m = 0, j = start;
    while (j < last) { xs[j] += j; m += xs[j]; j += step; }
    return m * 100 + j;
}

int main(void) {
    for (int n = 0; n < 40; n++) {
        uint64_t s = 0; int t = 0, at = 0;
        for (int i = 0; i < n; i++) {
            s += (uint64_t)i * 1000000007u + (1ull << (i % 64));
            int x = i * i - 7 * i;
            t += x;
            if (x > 20) at += i;
        }
        printf("%" PRIu64 " %d %d\n", s, t, at);
    }
    int xs[37];
    for (int i = 0; i < 37; i++) xs[i] = (i * 37) % 23;
    shift(xs, 37, 0);
    shift(xs, 37, 5);
    printf("[");
    for (int i = 0; i < 37; i++) printf(i ? ", %d" : "%d", xs[i]);
    printf("]\n");
    int64_t a[19] = {0}, b[19];
    for (int i = 0; i < 19; i++) b[i] = 5000000000;
    beside(a, b, 19);
    beside(a, a, 11);
    printf("[");
    for (int i = 0; i < 19; i++) printf(i ? ", %" PRId64 : "%" PRId64, a[i]);
    printf("]\n");
    int first = after(xs, xs, 37);
    int twos[37];
    for (int i = 0; i < 37; i++) twos[i] = 2;
    int second = after(xs, twos, 37);
    printf("%d %d\n", first, second);
    int sizes[] = {2, 3, 4, 10, 97, 1000, 65537};
    for (int k = 0; k < 7; k++) printf("%" PRIu64 "\n", strike(sizes[k]));
    for (int step = 1; step < 9; step++) {
        int ys[60];
        for (int i = 0; i < 60; i++) ys[i] = step;
        int one = count(ys, step % 3, step, 60), two = count(ys, 0, step + 16, 33);
        printf("%d %d %d\n", one, two, ys[24]);
    }
    int back = 0;
    for (int i = -5; i < 5; i++) back = back * 3 + xs[i < 0 ? i + 37 : i];
    printf("%d\n", back);
    printf("[[1.5, 1.5, 1.5], [1.5, 1.5, 8.0], [1.5, 1.5, 1.5], [1.5, 1.5, 1.5]] 4 [\"ab\", \"ab\"] []\n");
    printf("[4, 5, 6]\n");
    return 0;
}
