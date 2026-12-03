#include <stdio.h>

int main(void) {
    int x = 5;
    while (x > 0) {
        printf("x %d\n", x);
        x -= 2;
    }
    for (int i = 0; i < 3; i++) printf("i %d\n", i);
    int count = 0;
    for (;;) {
        count++;
        if (count >= 4) break;
    }
    printf("count %d\n", count);
    while (x < 3) x++;
    printf("x %d\n", x);
    return 0;
}
