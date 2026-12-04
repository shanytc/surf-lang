#include <stdio.h>

#define LIMIT 3
#define TWICE(x) ((x) * 2)

static int add(int a, int b) { return a + b; }
static int describe(int n) {
    if (n > LIMIT) return TWICE(n);
    return n;
}

int main(void) {
    int x = 1;
    printf("%d\n", x);
    printf("%d %d %d\n", add(2, 3), describe(2), describe(5));
    printf("/* not a comment in a string */ // nor this # or this\n");
    int y = 10 / 2;
    int *p = &y;
    double z = 6.0 / *p;
    printf("%d %.1f %d\n", y, z, x + y);
    return 0;
}
