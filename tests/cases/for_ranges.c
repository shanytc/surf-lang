#include <stdio.h>

int main(void) {
    for (int i = 0; i < 4; i++) printf("a %d\n", i);
    for (int i = -2; i <= 2; i++) printf("b %d\n", i);
    int n = 3;
    for (int i = n + 2 - 1; i >= 1; i--) printf("c %d\n", i);
    for (int i = 0; i < 10; i += 4) printf("d %d\n", i);
    for (int i = 0; i <= 10; i += 5) printf("e %d\n", i);
    for (int i = 9; i >= 0; i -= 3) printf("f %d\n", i);
    for (int i = 9; i >= 0; i -= 4) printf("g %d\n", i);
    int end = 3;
    for (int i = 0, stop = end; i < stop; i++) {
        end = 100;
        printf("h %d\n", i);
    }
    int i = 2;
    for (int j = i; j < i + 2; j++) printf("inner %d\n", j);
    printf("outer %d\n", i);
    int total = 0;
    for (int a = 1; a <= 4; a++)
        for (int b = a; b <= 4; b++) total += a * b;
    printf("total %d\n", total);
    return 0;
}
