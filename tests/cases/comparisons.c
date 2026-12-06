#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int main(void) {
    int a = 3, b = 5;
    printf("%s %s %s\n", truth(a < b), truth(a < a), truth(b < a));
    printf("%s %s %s\n", truth(a <= b), truth(a <= a), truth(b <= a));
    printf("%s %s %s\n", truth(a > b), truth(a > a), truth(b > a));
    printf("%s %s %s\n", truth(a >= b), truth(a >= a), truth(b >= a));
    printf("%s %s\n", truth(a == a), truth(a == b));
    printf("%s %s\n", truth(a != a), truth(a != b));
    printf("%s\n", truth(-1 < 1));
    return 0;
}
