#include <math.h>
#include <stdint.h>
#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

/* a whole number to a power, wrapping as Surf's does */
static uint32_t ipow(uint32_t base, int power) {
    uint32_t result = 1;
    while (power > 0) {
        if (power & 1) result *= base;
        base *= base;
        power >>= 1;
    }
    return result;
}
static uint64_t wpow(uint64_t base, int power) {
    uint64_t result = 1;
    while (power > 0) {
        if (power & 1) result *= base;
        base *= base;
        power >>= 1;
    }
    return result;
}
static int cube(int n) { return (int)ipow((uint32_t)n, 3); }
static double area(double r) { return 3.0 * pow(r, 2); }

int main(void) {
    int n = 5;
    int *p = &n;
    int **pp = &p;
    printf("%d %d %d %d %d %d %d %d %d\n", (int)ipow(2, 10), -(int)ipow(2, 2), (int)ipow((uint32_t)-2, 2), (int)ipow(2, 9), (int)ipow(n, 2), (int)ipow(n, 3), (int)ipow(2, n), 1, 1);
    printf("%d %d %d %d %s %d %d %d\n", 2 * 9, 4 * 3, 9 + 1, -25, truth(1), cube(4), cube(-3), 1);

    printf("%d %d %d %d %d\n", (int)ipow(*p, 2), (int)ipow(**pp, 2), n * *p, n * **pp, (int)ipow(2, *p));

    uint32_t u = 3;
    int64_t big = 3;
    uint64_t two = 2;
    printf("%d %d %d %u %u %d\n", (int)ipow(2, 31), (int)ipow(2, 32), (int)ipow(3, 30), ipow(u, 20), ipow(u, 21), (int)ipow(10, 9));
    printf("%lld %llu %llu %lld %lld %lld\n", (long long)wpow((uint64_t)big, 39), (unsigned long long)wpow(two, 63), (unsigned long long)wpow(two, 64), (long long)wpow(7, 3),
           (long long)wpow(2, 40), (long long)wpow((uint64_t)-3LL, 3));

    printf("%.4f %.4f %.4f %.4f %.4f %.4f\n", pow(2, -1), pow(2.0, 3), pow(2, 0.5), pow(n, -2), pow(4, 0.5) * 3, area(2.0));
    printf("%.4f %.4f %.4f\n", pow(1.5, 2), pow(9, 0.5), pow(10.0, -3));

    int squares = 0;
    for (int i = 1; i <= 4; i++) squares += (int)ipow(i, 2);
    int x = (int)ipow(2, 10) + 1;
    int y = 2;
    y = (int)ipow(y, (int)ipow(y, y));
    printf("%d %d %d\n", squares, x, y);
    return 0;
}
