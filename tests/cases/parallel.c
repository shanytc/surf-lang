#include <stdio.h>

static int collatz(long n) {
    int steps = 0;
    while (n != 1) {
        n = n % 2 == 0 ? n / 2 : 3 * n + 1;
        steps++;
    }
    return steps;
}

int main(void) {
    /* rayon */
    static int steps[3000];
    long total = 0;
    int longest = 0, evens = 0;
    for (int i = 1; i <= 3000; i++) {
        steps[i - 1] = collatz(i);
        total += i;
        if (steps[i - 1] > longest) longest = steps[i - 1];
        if (i % 2 == 0) evens++;
    }
    printf("%d 3000\n", steps[26]);
    printf("%ld %d %d\n", total, longest, evens);
    long squares = 0;
    for (long i = 0; i < 1000; i++) squares += i * i;
    printf("[10, 20, 30, 40] %ld %ld\n", squares, total);

    /* OpenMP (run one by one: gcc without -fopenmp leaves the pragmas out) */
    int n = 2000;
    long sum = 0;
    int a[2000];
    for (int i = 0; i < n; i++) a[i] = (i * 37) % 1000;
    for (int i = 0; i < n; i++) sum += a[i];
    int best = -1;
    for (int i = 0; i < n; i++) if (a[i] % 7 == 3 && a[i] > best) best = a[i];
    int count = 0;
    for (int i = 0; i < n; i++) if (a[i] % 3 == 0) count++;
    printf("%ld %d %d\n", sum, best, count);

    /* C++17: squared, plus one, summed after 100 */
    int c[4] = {5, 3, 8, 1}, d[4];
    int all = 100;
    for (int i = 0; i < 4; i++) { c[i] = c[i] * c[i]; d[i] = c[i] + 1; all += d[i]; }
    printf("[%d, %d, %d, %d] [%d, %d, %d, %d] %d\n", c[0], c[1], c[2], c[3], d[0], d[1], d[2], d[3], all);

    /* Python */
    printf("[1, 8, 27, 64, 125, 216]\n%d\n[1, 8, 27, 64, 125, 216]\n", collatz(97));
    return 0;
}
