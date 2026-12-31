#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#define DEBUG 0
#define LEVEL 2
static int by(const void *a, const void *b) { int64_t x = *(const int64_t *)a, y = *(const int64_t *)b; return (x > y) - (x < y); }
static int both(int n) {
    int64_t b[16];
    for (int i = 0; i < n; i++) { b[i] = (i * 7) % 5; }
    qsort(b, n, sizeof b[0], by);
    int sum = 0;
    for (int i = 0; i < n; i++) { sum = sum * 3 + (int)b[i]; }
    return sum;
}
static int orders(int n) {
    int sum = 0;
    for (int x = 0; x < 7; x++) { for (int i = 0; i < n; i++) { if ((i * 5) % 7 == x) { sum = sum * 2 + i; } } }
    return sum;
}
static int chain(int n) { if (n == 1) { return 10; } else if (LEVEL == 2 && n > 3) { return 30; } else { return 40; } }
static int inside(int n) { int sum = 0; for (int i = 0; i < n; i++) { sum += i; if (DEBUG != 0 || LEVEL >= 3) { return -1; } } return sum; }
int main(void) {
    printf("%d %d %d %d\n", 15, 4, 2, 9);
    printf("%d %d\n", both(6), orders(8));
    printf("%d %d %d\n", chain(1), chain(3), chain(4));
    printf("%d\n", inside(5));
    printf("quiet\n");
    return 0;
}
