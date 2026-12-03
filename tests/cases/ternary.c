#include <stdio.h>

int say(int v) {
    printf("say %d\n", v);
    return v;
}

int sign(int x) {
    return x < 0 ? -1 : x == 0 ? 0 : 1;
}

int main(void) {
    printf("%d %d %d\n", sign(-7), sign(0), sign(42));
    int a = 3, b = 8;
    int max = a > b ? a : b;
    printf("max %d\n", max);
    int r = a ? say(1) : say(2);
    printf("pick %d\n", r);
    r = 0 ? say(3) : say(4);
    printf("pick %d\n", r);
    printf("%d\n", (a < b ? a : b) * 10 + 1);
    int n = 0;
    for (int i = 0; i < 6; i++) n += i % 2 == 0 ? i : -i;
    printf("n %d\n", n);
    return 0;
}
