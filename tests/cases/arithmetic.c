#include <stdio.h>

int main(void) {
    int a = 7, b = 2, n = 0;
    printf("%d\n", a + b);
    printf("%d\n", a - b);
    printf("%d\n", a * b);
    printf("%d\n", a / b);
    printf("%d\n", a % b);
    printf("%d\n", 2 + 3 * 4);
    printf("%d\n", (2 + 3) * 4);
    printf("%d\n", 20 - 4 - 3);
    printf("%d\n", 100 / 10 / 5);
    printf("%d\n", 7 * 3 % 4);
    n = -a;
    printf("%d\n", n);
    printf("%d\n", n / b);
    printf("%d\n", n % b);
    printf("%d\n", -(a + b) * 2);
    int max = 2147483647;
    printf("%d\n", max + 1); /* wraps (compiled with -fwrapv) */
    /* Sulfur defines INT_MIN / -1 as INT_MIN (C leaves it undefined) */
    printf("%d %d %d\n", -2147483647 - 1, -2147483647 - 1, 0);
    return 0;
}
