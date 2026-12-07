#include <stdio.h>

static int fact(int k) { return k <= 1 ? 1 : k * fact(k - 1); }
static int fib(int k) { return k < 2 ? k : fib(k - 1) + fib(k - 2); }

int main(void) {
    printf("%d %d %d %d\n", fact(5), fact(10), fib(10), fib(20));
    return 0;
}
