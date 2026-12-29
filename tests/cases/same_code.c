#include <stdio.h>
static int area(int x, int y) { return x * y * 3 + 1; }
static int first(int n) { int t = 1; while (n > 1) { t = t * n % 1000003; n--; } return t; }
static int then_on(int n) { if (n > 40) { printf("big "); n = 40; } return first(n + 1); }
static int pong(int n);
static int ping(int n) { if (n < 1) { printf("ping "); return 1; } return pong(n - 1); }
static int pong(int n) { if (n < 1) { printf("pong "); return 2; } return ping(n - 1); }
int main(void) {
    printf("%d %d %d\n", area(3, 4), area(5, 6), area(3, 4) + area(5, 6));
    for (int n = 5; n < 9; n++) { int a = first(n), b = first(n + 1), c = first(n), d = then_on(n * 8); printf("%d %d %d %d\n", a, b, c, d); }
    int a = ping(7), b = ping(8), c = pong(7), d = pong(8);
    printf("%d %d %d %d\n", a, b, c, d);
    printf("121 121 25 9\n4 4 3 text longer than seven 4 z\n");
    return 0;
}
