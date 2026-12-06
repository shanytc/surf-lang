#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int main(void) {
    int t = 1, f = 0;
    printf("%s %s %s %s\n", truth(t && t), truth(t && f), truth(f && t), truth(f && f));
    printf("%s %s %s %s\n", truth(t || t), truth(t || f), truth(f || t), truth(f || f));
    printf("%s\n", truth(5 && 7));
    printf("%d %d\n", 12 & 10, 12 | 10);
    int mask = 6;
    printf("%d\n", mask & 3);
    printf("%d\n", -1 & 255);
    return 0;
}
