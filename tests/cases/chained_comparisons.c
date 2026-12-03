#include <stdio.h>

int say(int v) {
    printf("say %d\n", v);
    return v;
}

int main(void) {
    int x = 5;
    printf("%d %d %d\n", 0 < x && x < 10, 0 < x && x < 3, 10 > x && x > 0);
    printf("%d %d\n", 1 == 1 && 1 == 1, 2 == 2 && 2 != 3);
    printf("%d\n", 5 == 5 && 5 > 0);
    printf("%d\n", 0 <= x && x <= 5 && 5 < 6);
    if (0 <= x && x < 10) printf("in range\n");
    int m = say(5);
    printf("mid %d\n", 0 < m && m < 10);
    int r = 0;
    int first = say(1);
    if (10 < first) r = first < say(2);
    printf("stop %d\n", r);
    printf("%d\n", (1 < 2) < 0);
    return 0;
}
