#include <stdio.h>
#define SIZE 6

static int sum(const int *values, int n) {
    int total = 0;
    for (int i = 0; i < n; i++) total += values[i];
    return total;
}

static const int *largest(const int *values, int n) {
    const int *best = values;
    for (int i = 1; i < n; i++)
        if (values[i] > *best) best = values + i;
    return best;
}

static inline int sign(int x) {
    if (x > 0) return 1;
    else if (x < 0) return -1;
    else return 0;
}

static void classify(int x) {
    if (x % 2 == 0) {
        if (x % 3 == 0) printf("six %d\n", x);
        else printf("even %d\n", x);
    } else printf("odd %d\n", x);
}

int main(void) {
    int a[SIZE] = {4, -2, 9, 0, 7, 9};
    int *p = a;
    if (p) *p = 5;
    if (a[1] < 0) a[1] = -a[1]; else a[1] = 100;
    printf("%d %d %d%d%d\n", sum(a, SIZE), *largest(a, SIZE), sign(-8), sign(0), sign(3));
    int i = 0, steps = 0;
    while (i < SIZE) i += 2;
    while (i > 0) { i--; steps++; }
    for (int k = 0; k < 4; k++) classify(k + 3);
    if ((a[0] + a[1]) % 2 == 1) { printf("odd sum %d\n", steps); }
    if ((i == 0) && (steps > 3)) {
        printf("done\n");
    }
    return 0;
}
