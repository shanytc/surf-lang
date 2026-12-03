#include <stdio.h>
#include <stdlib.h>

int say(int v) {
    printf("say %d\n", v);
    return v;
}

int main(void) {
    int r;
    r = say(0) && say(1);
    printf("a %d\n", r);
    r = say(2) && say(3);
    printf("b %d\n", r);
    r = say(4) || say(5);
    printf("c %d\n", r);
    r = say(0) || say(6);
    printf("d %d\n", r);
    r = say(0) || (say(0) && say(7));
    printf("e %d\n", r);
    r = (say(8) && say(9)) || say(10);
    printf("f %d\n", r);
    int *p = 0;
    if (p != 0 && *p == 1) printf("never\n");
    int i = 5;
    int *a = malloc(4 * 4);
    if (i < 4 && a[i] == 0) printf("never\n");
    printf("done\n");
    return 0;
}
