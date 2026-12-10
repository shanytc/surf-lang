/* Calls a function returns from, made jumps to the function called (see tail_calls.sf) */
#include <stdio.h>

static int twice(int x) { return x * 2 + 1; }
static int pass(int x, int y) { return twice(x + y); }

static double half(double x) { return x / 2.0; }
static double pass_float(double x) { return half(x + 1.5); }

static void show(int a, double b) { printf("%d %.2f\n", a, b); }
static void report(int a) { show(a, a * 0.25); }

/* many values live: registers kept for the caller are given back before the jump */
static int mix(int a, int b, int c, int d) {
    int e = a * b, f = c * d, g = a + d, h = b - c, i = e ^ f, j = g * h;
    return pass(e + f + g, h + i + j);
}

/* deep: each call a jump, or not, the same either way */
static int count_down(int n, int total) {
    if (n == 0) return total;
    return count_down(n - 1, total + n % 7);
}

static int sum(const int *a, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s += a[i];
    return s;
}
/* an array of its own passed: the call isn't a jump (the frame would be gone) */
static int local_array(int k) {
    int a[8];
    for (int i = 0; i < 8; i++) a[i] = i * k;
    return sum(a, 8);
}

/* five arguments: on Windows the fifth goes on the stack */
static int five(int a, int b, int c, int d, int e) { return a + b * 2 + c * 3 + d * 4 + e * 5; }
static int call_five(int x) { return five(x, x + 1, x + 2, x + 3, x + 4); }

int main(void) {
    printf("%d %d\n", pass(3, 4), mix(2, 3, 4, 5));
    printf("%.3f\n", pass_float(2.25));
    report(7);
    printf("%d\n", count_down(3000, 0));
    printf("%d %d\n", local_array(3), call_five(10));
    return 0;
}
