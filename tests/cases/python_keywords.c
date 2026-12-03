#include <stdio.h>

int main(void) {
    int a = 3, b = 0;
    printf("%d %d %d\n", a && b, a || b, !b);
    printf("%d\n", !(a == 3));
    printf("%d\n", (!a) == 3);
    printf("%d\n", !(a > 5) && b == 0);
    printf("%d %d\n", 1, 0);
    int flag = 1;
    if (flag && !b) printf("yes\n");
    while (!(a == 0)) a -= 1;
    printf("a %d\n", a);
    printf("%d\n", (a == 0 && b == 0) || 0);
    return 0;
}
