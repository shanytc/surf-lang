#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int main(void) {
    int a = 3, b = 0;
    printf("%s %s %s\n", truth(a && b), truth(a || b), truth(!b));
    printf("%s\n", truth(!(a == 3)));
    printf("%s\n", truth((!a) == 3));
    printf("%s\n", truth(!(a > 5) && b == 0));
    printf("%s %s\n", truth(1), truth(0));
    int flag = 1;
    if (flag && !b) printf("yes\n");
    while (!(a == 0)) a -= 1;
    printf("a %d\n", a);
    printf("%s\n", truth((a == 0 && b == 0) || 0));
    return 0;
}
