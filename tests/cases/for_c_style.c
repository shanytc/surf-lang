#include <stdio.h>

int main(void) {
    for (int i = 0; i < 4; i++) printf("up %d\n", i);
    for (int i = 3; i >= 0; i--) printf("down %d\n", i);
    for (int i = 1; i <= 100; i *= 3) printf("times3 %d\n", i);
    int a = 0, b = 10;
    for (a = 0; a < b; a++, b--) printf("ab %d %d\n", a, b);
    int n = 0;
    for (;;) {
        n += 1;
        if (n == 5) break;
    }
    printf("n %d\n", n);
    int k = 0;
    for (; k < 3;) k++;
    printf("k %d\n", k);
    for (int i = 0; i < 3; ++i)
        for (int j = 0; j < 3; j++) {
            if (j == i) continue;
            printf("pair %d %d\n", i, j);
        }
    return 0;
}
