#include <stdio.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int say(int v) {
    printf("say %d\n", v);
    return v;
}

int main(void) {
    int x = 5;
    printf("%s %s %s\n", truth(0 < x && x < 10), truth(0 < x && x < 3), truth(10 > x && x > 0));
    printf("%s %s\n", truth(1 == 1 && 1 == 1), truth(2 == 2 && 2 != 3));
    printf("%s\n", truth(5 == 5 && 5 > 0));
    printf("%s\n", truth(0 <= x && x <= 5 && 5 < 6));
    if (0 <= x && x < 10) printf("in range\n");
    int m = say(5);
    printf("mid %s\n", truth(0 < m && m < 10));
    int r = 0;
    int first = say(1);
    if (10 < first) r = first < say(2);
    printf("stop %s\n", truth(r));
    printf("%s\n", truth((1 < 2) < 0));
    return 0;
}
