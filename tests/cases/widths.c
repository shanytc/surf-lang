#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

typedef struct { int a, b, c; } Triple;

int data[8] = {10, 20, 30, 40, 50, 60, 70, 80};
int steps[4] = {-1, 3, -1, -2};
int next_value = 0;

static int next(void) {
    next_value += 1;
    return next_value;
}

static int weigh(int a, int b, int c) {
    int total = 0;
    for (int i = 0; i < 3; i++) {
        total = total * 10 + a;
        a = b;
        b = c;
    }
    return total;
}

/* Surf's division: by -1 it negates, wrapping around */
static int quotient(int a, int b) { return b == -1 ? (int)(0u - (unsigned)a) : a / b; }
static int remainder_of(int a, int b) { return b == -1 ? 0 : a % b; }

int main(void) {
    int *p = &data[3];
    int total = 0;
    for (int i = 0; i < 4; i++) {
        int k = steps[i];
        total = total * 7 + p[k] + *(p + k) - *(p - k);
    }
    printf("%d\n", total);
    // loops whose counters go below 0 while they move a pointer (a counter that can't is used
    // as it is; one that can takes its sign along): up from below 0, down to below 0, by two
    // steps at once, changed in the body, started from memory
    int *mid = &data[4];
    int swept = 0;
    for (int i = -3; i < 3; i++) {
        swept = (int)((unsigned)swept * 3u) + mid[i];
    }
    for (int i = 2; i > -4; i--) {
        swept = (int)((unsigned)swept * 3u) + mid[i] - *(mid + i);
    }
    for (int i = 3; i > 0; i--) {
        swept = (int)((unsigned)swept * 3u) + mid[i] + mid[i - 4];
    }
    int count = steps[1];
    for (int i = steps[3]; i < count; i++) {
        swept = (int)((unsigned)swept * 3u) + mid[i];
    }
    for (int i = 0; i < 2; i++, i -= 2) {
        swept = (int)((unsigned)swept * 3u) + mid[i];
        if (i < -3) break;
    }
    for (int i = 0; i < count; i += 2) {
        swept = (int)((unsigned)swept * 3u) + mid[i - 3];
    }
    int below = steps[3] - 2;
    for (int i = 2; i > below; i--) {
        swept = (int)((unsigned)swept * 3u) + mid[i];
    }
    for (int i = 3; i > 0; i--) {
        swept = (int)((unsigned)swept * 3u) + mid[i - 2];
    }
    for (int i = 0; i < 2; i -= 2, i++) {
        swept = (int)((unsigned)swept * 3u) + mid[i];
        if (i < -3) break;
    }
    int w = 0;
    int resets = 0;
    while (w < 4) {
        if (w == 2 && resets == 0) {
            w = -3;
            resets = 1;
        }
        swept = (int)((unsigned)swept * 3u) + mid[w];
        w += 1;
    }
    w = -4;
    while (w < 3) {
        swept = (int)((unsigned)swept * 3u) + mid[w];
        w += 1;
    }
    w = 3;
    while (w >= -4) {
        swept = (int)((unsigned)swept * 3u) + mid[w];
        w -= 1;
    }
    w = 3;
    while (w > 0 && swept != 0) {
        swept = (int)((unsigned)swept * 3u) + mid[w] + mid[w - 4] + mid[0 - w];
        w -= 1;
    }
    printf("%d\n", swept);
    int *q = &data[7];
    int walked = 0;
    while (q != &data[0]) {
        q = q + steps[0];
        walked = walked * 3 + *q;
    }
    printf("%d\n", walked);
    int minus = steps[0];
    unsigned char *none = (unsigned char *)(intptr_t)minus;
    printf("%s %s\n", truth(none == (unsigned char *)-1), truth(none != (unsigned char *)0));
    Triple ts[8];
    Triple *first = &ts[1];
    Triple *last = &ts[6];
    printf("%d %d\n", (int)(last - first), (int)(first - last));
    int smallest = -2147483647 - 1;
    for (int i = 0; i < 3; i++) {
        int d = steps[i];
        printf("%d %d %d %d %d\n", quotient(7, d), remainder_of(7, d), quotient(-9, d), quotient(smallest, d), remainder_of(smallest, d));
    }
    printf("%d %d\n", (int)labs(steps[3]), (int)labs(steps[1]));
    printf("%ld %5d|%-4d|%x %s%c\n", (long)steps[3], steps[0], steps[1], 255, "text", 33);
    printf("%d %d\n", (int)sizeof(int) - 1, 3 - (int)sizeof(Triple));
    /* Surf works a call's arguments out right to left */
    int c1 = next(), b1 = next(), a1 = next();
    printf("%d\n", weigh(a1, b1, c1));
    int c2 = next(), a2 = next();
    printf("%d\n", weigh(a2, 0, c2));
    int second = next(), first_one = next();
    printf("%d %d\n", first_one, second);
    return 0;
}
