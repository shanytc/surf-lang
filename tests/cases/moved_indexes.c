#include <stdio.h>

static int comb(int *a, int n) {
    int gap = n, swapped = 1, swaps = 0;
    while (gap > 1 || swapped) {
        gap = gap * 10 / 13;
        if (gap < 1) gap = 1;
        swapped = 0;
        for (int i = 0; i < n - gap; i++) {
            if (a[i] > a[i + gap]) {
                int t = a[i];
                a[i] = a[i + gap];
                a[i + gap] = t;
                swapped = 1;
                swaps++;
            }
        }
    }
    return swaps;
}

static int behind(int *a, int n, int back) {
    int total = 0;
    for (int i = back; i < n; i++) total += a[i + -back] * (i + 1);
    return total;
}

static int tree(int n) {
    int x = 0, steps = 0;
    while (x < n) {
        x = 2 * x + 1;
        steps++;
    }
    return x * 100 + steps;
}

int main(void) {
    int a[300];
    int state = 7;
    for (int i = 0; i < 300; i++) {
        state = (state * 75 + 74) % 65537;
        a[i] = state % 1000 - 500;
    }
    int swaps = comb(a, 300);
    int sorted = 1;
    for (int i = 0; i < 299; i++) {
        if (a[i] > a[i + 1]) sorted = 0;
    }
    printf("%d %d %d %d\n", swaps, sorted, a[0], a[299]);
    for (int back = 0; back < 4; back++) printf("%d\n", behind(a, 300, back));
    printf("%d %d %d\n", tree(1000), tree(1), tree(0));
    int b[40], c[40];
    for (int i = 0; i < 40; i++) b[i] = i * i - 50;
    for (int i = 0; i < 32; i++) c[i] = b[i] * 3;
    for (int i = 4; i < 20; i++) c[i] += b[i];
    for (int i = 3; i < 20; i++) c[i] -= 1;
    for (int i = 32; i < 40; i++) c[i] = b[i] + 7;
    int total = 0;
    for (int i = 0; i < 40; i++) total = total * 7 + c[i];
    printf("%d\n", total);
    return 0;
}
