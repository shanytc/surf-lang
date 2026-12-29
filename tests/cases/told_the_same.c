#include <stdio.h>
#include <stdint.h>
static int scaled(int x, int by, int plus) { return by == 0 ? -1 : by < 0 ? x / -by : x * by + plus; }
static int passed_on(int x, int by) { return scaled(x, by, 5) + by; }
static int64_t steps(int64_t from, int64_t to, int64_t step) {
    if (step > 0) return from < to ? (to - from - 1) / step + 1 : 0;
    return from > to ? (from - to - 1) / -step + 1 : 0;
}
static int64_t halved(int64_t n, int times) {
    int64_t made = 0;
    while (times-- > 0) { n /= 2; made += n; }
    return made;
}
static int64_t through(int64_t n) { return n * 1000 + 77; }
static int64_t wide(int64_t a, uint64_t b) { return a ^ (int64_t)(b >> 3); }
static int depth(int n, int step) { return n <= 0 ? step : depth(n - step, step) + 1; }
static int swapped(int a, int b, int n) { return n == 0 ? a * 10 + b : swapped(b, a, n - 1); }
int main(void) {
    int t = 0, all = 0;
    for (int i = 0; i < 10; i++) t += passed_on(i, 3);
    printf("%d %d\n", t, passed_on(100, 3));
    for (int i = 0; i < 7; i++) all += (int)steps(i, 30, 1);
    printf("%d %d %lld %lld %lld\n", all, (int)steps(3, 40, 1), (long long)steps(9, 0, -2), (long long)steps(1, 0, -2), (long long)steps(0, 100, 7));
    printf("%lld %lld %lld %lld\n", (long long)halved(5000000000, 4), (long long)halved(5000000000, 4), (long long)through(12), (long long)through(12));
    printf("%lld %lld\n", (long long)wide(-9000000000, UINT64_MAX), (long long)wide(-9000000000, UINT64_MAX));
    printf("%d %d %d\n", depth(10, 3), swapped(1, 2, 3), swapped(1, 2, 4));
    printf("%d %d %d %d\n", 8, 12, 8, 8);
    printf("%d %d %g %g\n", 'a' + 200, 'a' + 200, 1.5, 2.5);
    printf("%d %d %d\n", 2, 4, 6);
    return 0;
}
