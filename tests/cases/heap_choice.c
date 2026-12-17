#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int moves = 0;
int numbers[600];
int seed = 11;

static int next(void) {
    seed = (seed * 75 + 74) % 65537;
    return seed % 1000 - 500;
}

static void sift_down(int *a, int start, int end) {
    int root = start;
    while (1) {
        int child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 < end && a[child] < a[child + 1]) child += 1;
        if (a[root] >= a[child]) break;
        int t = a[root];
        a[root] = a[child];
        a[child] = t;
        moves += 1;
        root = child;
    }
}

static void heap_sort(int *a, int n) {
    for (int start = n / 2 - 1; start >= 0; start--) sift_down(a, start, n);
    for (int end = n - 1; end > 0; end--) {
        int t = a[0];
        a[0] = a[end];
        a[end] = t;
        sift_down(a, 0, end);
    }
}

static int sift_up_down(int *a, int root, int end) {
    int steps = 0;
    while (1) {
        int child = 2 * root + 1;
        if (child >= end) break;
        if (child + 1 <= end - 1 && a[child + 1] < a[child]) child += 1;
        if (a[root] <= a[child]) break;
        int t = a[root];
        a[root] = a[child];
        a[child] = t;
        steps += 1;
        root = child;
    }
    return steps;
}

static int sorted(int *a, int n) {
    for (int i = 1; i < n; i++)
        if (a[i - 1] > a[i]) return 0;
    return 1;
}

static int weighed(int *a, int n) {
    int sum = 0;
    for (int i = 0; i < n; i++) sum += (i % 7 + 1) * a[i];
    return sum;
}

int main(void) {
    int sizes[8] = {600, 300, 257, 256, 50, 2, 1, 0};
    for (int k = 0; k < 8; k++) {
        int n = sizes[k];
        for (int i = 0; i < n; i++) numbers[i] = next();
        moves = 0;
        heap_sort(&numbers[0], n);
        int s = sorted(&numbers[0], n);
        printf("%d %d %s %d\n", n, moves, truth(s), weighed(&numbers[0], n));
    }
    for (int i = 0; i < 400; i++) numbers[i] = next();
    int steps = 0;
    for (int start = 199; start >= 0; start--) steps += sift_up_down(&numbers[0], start, 400);
    printf("least %d %d %d\n", steps, numbers[0], weighed(&numbers[0], 400));
    return 0;
}
