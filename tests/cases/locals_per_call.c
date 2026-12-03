#include <stdio.h>

void counter(void) {
    int c = 0;
    c += 1;
    printf("%d\n", c);
}

void countdown(int n) {
    int label = n * 10;
    if (n > 0) {
        countdown(n - 1);
    }
    printf("%d\n", label);
}

int bump(int n) {
    n += 100;
    return n;
}

int main(void) {
    counter();
    counter();
    int i = 0;
    while (i < 3) {
        int k = 100;
        k += i;
        printf("%d\n", k);
        i += 1;
    }
    countdown(3);
    int x = 1;
    printf("%d %d\n", bump(x), x);
    return 0;
}
