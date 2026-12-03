#include <stdio.h>

int main(void) {
    int a = 3, b = 5;
    printf("%d %d %d\n", a < b, a < a, b < a);
    printf("%d %d %d\n", a <= b, a <= a, b <= a);
    printf("%d %d %d\n", a > b, a > a, b > a);
    printf("%d %d %d\n", a >= b, a >= a, b >= a);
    printf("%d %d\n", a == a, a == b);
    printf("%d %d\n", a != a, a != b);
    printf("%d\n", -1 < 1);
    return 0;
}
