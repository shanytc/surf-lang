#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int say(int v) {
    printf("say %d\n", v);
    return v;
}

int main(void) {
    int r;
    r = say(0) && say(1);
    printf("a %s\n", truth(r));
    r = say(2) && say(3);
    printf("b %s\n", truth(r));
    r = say(4) || say(5);
    printf("c %s\n", truth(r));
    r = say(0) || say(6);
    printf("d %s\n", truth(r));
    r = say(0) || (say(0) && say(7));
    printf("e %s\n", truth(r));
    r = (say(8) && say(9)) || say(10);
    printf("f %s\n", truth(r));
    int *p = 0;
    if (p != 0 && *p == 1) printf("never\n");
    int i = 5;
    int *a = malloc(4 * 4);
    if (i < 4 && a[i] == 0) printf("never\n");
    printf("done\n");
    return 0;
}
