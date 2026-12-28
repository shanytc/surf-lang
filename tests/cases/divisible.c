#include <stdint.h>
#include <stdio.h>
#include <limits.h>
static int halves(int x) { return (x % 2 == 0) + (x % -2 != 0) * 2; }
static int told(int x) {
    int n = 0;
    if (x % 2 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % 3 == 0));
    n = x % 4 != 0 ? (int)(n * 5u) : n + 11;
    n += x % -5 != 0;
    if (x % 6 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % 7 == 0));
    n = x % 9 != 0 ? (int)(n * 5u) : n + 11;
    n += x % 10 != 0;
    if (x % -12 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % 24 == 0));
    n = x % 60 != 0 ? (int)(n * 5u) : n + 11;
    n += x % 100 != 0;
    if (x % 365 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % -641 == 0));
    n = x % 1000 != 0 ? (int)(n * 5u) : n + 11;
    n += x % 1024 != 0;
    if (x % 3072 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % 65537 == 0));
    n = x % -1000000007 != 0 ? (int)(n * 5u) : n + 11;
    n += x % 1610612736 != 0;
    if (x % 2147483646 == 0) n = (int)(n * 3u + 1);
    n = (int)(n * 2u + (x % 2147483647 == 0));
    return n;
}
static int leap(int year) { return year >= 0 && ((year % 4 == 0 && year % 100 != 0) || year % 400 == 0); }

static int others(int n) {
    int c[6] = {0}, bits = 0;
    for (int i = 0; i < n; i++) {
        int x = i * 7919 % 251, s = x * 200 - 25000;
        uint32_t w = (uint32_t)x * 17000000u;
        int64_t far = x * 10000000000LL - 900000000000LL;
        double h = x * 0.5;
        c[0] += x > 100; c[1] += s > 100; c[2] += w > 2200000000u; c[3] += far > 100; c[4] += h > 100.0; c[5] += !(h <= 60.0 || x == 250);
        bits += x < s;
    }
    return ((((((c[0] * 7 + c[1]) % 1000003 * 7 + c[2]) % 1000003 * 7 + c[3]) % 1000003 * 7 + c[4]) % 1000003 * 7 + c[5]) % 1000003) * 7 + bits;
}

int main(void) {
    int edges[] = {0, 1, 2, 3, 100, 2147483647, 2147483646, 2147483645, 1073741824, 1610612736, 1073741823, 65537, 131074, 1000000007};
    for (int i = 0; i < 14; i++) printf("%d %d %d %d\n", told(edges[i]), told(-edges[i]), halves(edges[i]), halves(-edges[i]));
    printf("%d %d %d\n", told(INT_MIN), told(INT_MIN + 2), halves(INT_MIN));
    uint32_t sum = 0;
    for (int i = -3000; i < 3000; i++) { sum = sum * 31 + (uint32_t)told(i); sum = sum * 31 + (uint32_t)halves(i); }
    uint32_t x = 12345;
    for (int i = 0; i < 200000; i++) { x = x * 1103515245u + 12345u; sum = sum * 31 + (uint32_t)told((int)x); }
    printf("%u\n", sum);
    int leaps = 0;
    for (int y = -8; y < 2401; y++) leaps += leap(y);
    printf("%d\n", leaps);
    int sizes[] = {0, 1, 3, 4, 5, 8, 15, 16, 17, 33, 100, 1001};
    for (int s = 0; s < 12; s++) {
        int n = sizes[s], over = 0, same = 0, small = 0, far = 0;
        uint32_t mixed = 0;
        for (int i = 0; i < n; i++) {
            int a = i * 37 % 61 - 30, b = i * 53 % 59 - 29;
            over += a > b; same += a == b; small += a < 10 && b >= -5; far += a < -20 || b > 20 || a > 28;
            mixed = mixed * 31 + (uint32_t)((a != b) * 3 + (b <= 4));
        }
        printf("%d: %d %d %d %d %u %d\n", n, over, same, small, far, mixed, others(n));
    }
    return 0;
}
