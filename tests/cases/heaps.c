#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define DOWN(NAME, T) static void NAME(T *a, int start, int end) { \
    int root = start; T value = a[root]; \
    for (;;) { int child = 2 * root + 1; if (child >= end) break; \
        if (child + 1 < end && a[child] < a[child + 1]) child++; \
        if (a[child] <= value) break; a[root] = a[child]; root = child; } \
    a[root] = value; } \
static void NAME##_sort(T *a, int n) { for (int i = n / 2 - 1; i >= 0; i--) NAME(a, i, n); \
    for (int end = n - 1; end > 0; end--) { T t = a[0]; a[0] = a[end]; a[end] = t; NAME(a, 0, end); } }
DOWN(ints, int) DOWN(longs, long long) DOWN(bytes, uint8_t) DOWN(doubles, double) DOWN(shorts, short)
int main(void) {
    int sizes[] = {1, 2, 3, 200, 256, 257, 258, 1000, 5000};
    for (int s = 0; s < 9; s++) {
        int n = sizes[s], x = 12345;
        int *a = malloc(n * sizeof *a); long long *b = malloc(n * sizeof *b); uint8_t *c = malloc(n);
        double *d = malloc(n * sizeof *d); short *e = malloc(n * sizeof *e);
        for (int i = 0; i < n; i++) {
            x = (int)((unsigned)x * 1103u + 12345u) % 1000003;
            a[i] = x; b[i] = x * -5000000000ll; c[i] = (uint8_t)(x % 256); d[i] = x * 0.37; e[i] = (short)(x % 30000 - 15000);
        }
        ints_sort(a, n); longs_sort(b, n); bytes_sort(c, n); doubles_sort(d, n); shorts_sort(e, n);
        printf("%d 0 %d %lld %d %d %d\n", n, a[n - 1], b[0], c[n / 2], d[n / 2] > d[0], e[0]);
        free(a); free(b); free(c); free(d); free(e);
    }
    return 0;
}
