#include <stdio.h>
#include <stdlib.h>

static long long total(const int *xs, int n) {
    long long sum = 0;
    for (int i = 0; i < n; i++) sum += xs[i];
    return sum;
}

static int *numbers(int n, int step) {
    int *xs = malloc(sizeof(int) * n);
    for (int i = 0; i < n; i++) xs[i] = (int)((unsigned)i * (unsigned)step) % 1000;
    return xs;
}

int main(void) {
    int *stays = numbers(300000, 7);
    long long sum = 0;
    int sizes[6] = {200000, 1500000, 90000, 700000, 2500000, 40000};
    for (int s = 0; s < 6; s++) {
        int n = sizes[s];
        int *xs = numbers(n, 3);
        sum += total(xs, n);
        free(xs);
        sum += n / 8 + (n / 4 - 1) % 10;
    }
    printf("%lld\n", sum);
    for (int round = 0; round < 6; round++) {
        int n = 400000 + round % 2 * 200000;
        int *xs = numbers(n, 11);
        sum += xs[399999] + total(xs, n);
        free(xs);
    }
    printf("%lld\n", sum);
    printf("%d %d %d\n", 299999, 300000, 70000);
    printf("%d %d %d %d\n", 999999, 999999, 1000000, 333334);
    printf("%lld %d\n", total(stays, 300000), 300000);
    free(stays);
    return 0;
}
