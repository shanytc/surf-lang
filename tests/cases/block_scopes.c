#include <stdio.h>

int main(void) {
    int x = 1;
    if (x == 1) {
        int x2 = x + 10;
        printf("inner %d\n", x2);
        if (1) {
            int x3 = x2 * 2;
            printf("innermost %d\n", x3);
        }
        printf("inner again %d\n", x2);
    }
    printf("outer %d\n", x);
    for (int i = 0; i < 2; i++) {
        int y = i * 5;
        printf("y %d\n", y);
    }
    for (int i = 10; i < 12; i++) {
        int y = i;
        printf("y %d\n", y);
    }
    int i = 7;
    for (int j = 0; j < 2; j++) printf("c-style %d\n", j);
    printf("i %d\n", i);
    while (i < 9) {
        int step = 1;
        i += step;
    }
    printf("i %d\n", i);
    return 0;
}
