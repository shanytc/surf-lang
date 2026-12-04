#include <stdio.h>

static const char *classify(int n) {
    if (n < 0) return "negative";
    else if (n == 0) return "zero";
    else if (n < 10) return "small";
    else return "big";
}

static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

static int mixed(int n) {
    int total = 0;
    for (int i = 0; i < n; i++) {
        if (i % 3 == 0) continue;
        total += i;
    }
    return total;
}

int main(void) {
    int total = 0;
    for (int i = 0; i < 10; i++) {
        if (i % 2 == 0) continue;
        else if (i == 7) {}
        else total += i;
    }
    printf("%d\n", total);
    int n = 0;
    while (n < 3) n += 1;
    printf("%d %d\n", n, fib(12));
    int xs[] = {-5, 0, 7, 42};
    for (int i = 0; i < 4; i++) printf("%s\n", classify(xs[i]));
    int c = 5, s = 1;
    c += 2;
    c += 1;
    s += 2 * 10;
    printf("%d %d\n", c, s);
    printf("%s %d\n", "ada", mixed(10));
    for (int i = 0; i < 3; i++)
        for (int j = 0; j < 3; j++)
            if (i == j) printf("%d%d\n", i, j);
    return 0;
}
