#include <stdio.h>

int main(void) {
    int t = 1, f = 0;
    printf("%d %d %d %d\n", t && t, t && f, f && t, f && f);
    printf("%d %d %d %d\n", t || t, t || f, f || t, f || f);
    printf("%d\n", 5 && 7);
    printf("%d %d\n", 12 & 10, 12 | 10);
    int mask = 6;
    printf("%d\n", mask & 3);
    printf("%d\n", -1 & 255);
    return 0;
}
