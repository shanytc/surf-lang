#include <stdio.h>
#include <string.h>

static const char *truth(int value) { return value ? "true" : "false"; }

int g = 10;
static int bump(void) { g += 5; return 1; }
static int pair(int a, int b) { return a * 1000 + b; }
static int grow(int *p) { *p = *p * 2; return 3; }
static void dead_float(int n) {
    double x = 1;
    x += n;
    printf("%.1f\n", x);
}

int main(void) {
    int left = g, right = bump();
    printf("%d %d\n", left + right, g);
    int first = bump(), second = g;
    int both = pair(first, second);
    int shown = g, before = g, last = bump();
    printf("%d %d %d\n", both, shown, pair(before, last));
    int x = 4;
    int lx = x, rx = grow(&x);
    printf("%d %d\n", lx * rx, x);
    int y = 7;
    printf("%d %d %d %d %d %d %d %d %d\n", 2 * y, 100 - y, y - 100, 3 + y * 2, y << 2, -9 >> 1, y & 3, y | 8, y ^ 5);
    printf("%s %s %s %s %s %s\n", truth(5 < y), truth(5 > y), truth(y == 7), truth(7 != y), truth(y >= 8), truth(-1 <= y));
    int a[] = {10, 20, 30, 40};
    int *p = a;
    printf("%d %d %d %d %d\n", *(p + 2), *(p + 3 - 1), p[1] + 0, *(a + 3 - 2), *(a + 3) - *(a - 1 + 1));
    int total = 0;
    for (int i = 0; i < 20; i++) {
        if ((i % 2 == 0 && i > 4) || i == 1) total += i;
        else if (!(i < 15) && !(i == 17)) total -= 1;
    }
    int n = 0;
    while (n < 10 && !(n * n > 30)) n += 1;
    int big = n > 5 ? 100 : 200;
    int none = 0;
    if (none) printf("never\n");
    if (!none && (g > 100 || y == 7)) printf("yes\n");
    printf("%d %d %d\n", total, n, big);

#define LEVEL 2
    if (none) printf("never\n");
    else printf("else of 0\n");
    if (-1) printf("-1 holds\n");
    else printf("never\n");
    if (LEVEL > 2) printf("never\n");
    else if (LEVEL == 2) printf("level 2\n");
    else printf("never\n");
    while (none) printf("never\n");
    int picked = none ? 10 : -3 ? 20 : 30;
    printf("%d %d\n", picked, LEVEL * 12 - 1);
    printf("%c %c %d %c\n", 'a' + 2, 'z' - LEVEL, 'b' - 'a', LEVEL + 'A');
    dead_float(2);

    int low = 3;
    int high = 10;
    low = low + g - g;
    if (low - high < 0) printf("negative\n");
    int below = (low - high) * 2 < -5;
    int area = low * high;
    if (area - high * high > -100 && low - area <= -27) printf("%s %d %d\n", truth(below), low - high, area - high * high);

    if (strcmp("apple", "banana") < 0) printf("apple first\n");
    printf("%s %s\n", truth(strcmp("b", "a") > 0), truth(strcmp("same", "same") == 0));
    int ranged = 0, apart = 6 + bump();
    for (int v = -3; v < 13; v++) {
        if (v >= 0 && v < 10) ranged += 1;
        if (v >= 0 && v <= 10) ranged += 100;
        if (v < 0 || v >= 10) ranged += 10000;
        if (v < 0 || v > 10) ranged += 1000000;
        if (v >= 0 && apart < 5) ranged += 100000000;
        if (apart < 0 || v >= 12) ranged += 20000000;
    }
    printf("%d\n", ranged);
    printf("pointers compared whole\n");
    if (getchar() < 0) printf("no more input\n");
    return 0;
}
