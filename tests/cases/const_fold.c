#include <stdio.h>

int main(void) {
    int a = 2 + 3 * 4, b = (10 - 4) / 2, c = 17 % 5, d = 6 & 3, e = 6 | 3, f = 2 && 0, g = 0 || 3;
    printf("%d %d %d %d %d %d %d\n", a, b, c, d, e, f, g);
    return 0;
}
