#include <stdio.h>

int minus(int a, int b) {
    return a - b;
}

int mix(int a, int b, int c) {
    return a * 100 + b * 10 + c;
}

int plus(int a, int b) {
    return a + b;
}

int square(int x) {
    return x * x;
}

void nothing(void) {
    printf("side effect\n");
}

int early(int n) {
    if (n > 5) {
        return 1;
    }
    return 0;
}

int main(void) {
    printf("%d\n", minus(10, 3));
    printf("%d\n", mix(1, 2, 3));
    printf("%d\n", plus(plus(1, 2), plus(3, 4)));
    printf("%d\n", square(square(3)));
    printf("%d\n", square(2) + square(3));
    nothing();
    printf("%d %d\n", early(9), early(2));
    int r = minus(1, 2);
    printf("%d\n", r);
    return 0;
}
