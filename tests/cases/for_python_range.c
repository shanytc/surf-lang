#include <stdio.h>

int main(void) {
    for (int i = 0; i < 3; i++) printf("a %d\n", i);
    for (int i = 2; i < 5; i++) printf("b %d\n", i);
    for (int i = 0; i < 10; i += 3) printf("c %d\n", i);
    for (int i = 10; i > 0; i -= 4) printf("d %d\n", i);
    for (int i = 3; i >= 0; i--) printf("e %d\n", i);
    for (int i = 9; i >= 1; i -= 4) printf("f %d\n", i);
    for (int i = 0; i < 5; i += 2) printf("g %d\n", i);
    for (int i = 5; i > 0; i -= 2) printf("h %d\n", i);
    int sum = 0;
    for (int i = 1; i < 101; i++) sum += i;
    printf("sum %d\n", sum);
    return 0;
}
