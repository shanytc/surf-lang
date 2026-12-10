/* Tests joined with `or`, and numbers passed to printf (see joined_tests.sf) */
#include <stdio.h>

unsigned seed = 31;
static int next(int n) {
    seed = seed * 1103515245u + 12345u;
    return (int)((seed >> 16) % (unsigned)n);
}

static int inside(int x, int y) {
    if (x >= 0 && x < 16 && y >= 0 && y < 16) return 1;
    return 0;
}
static int three(int x, int y, int z) {
    return x >= 0 && x < 8 && y >= 0 && y < 8 && z >= 0 && z < 8;
}
static int both_zero(int a, int b) {
    if (a == 0 && b == 0) return 7;
    return 3;
}
static int any_set(int a, int b, int c) {
    if (a != 0 || b != 0 || c != 0) return 1;
    return 0;
}
/* different powers, a power and 0, signed below: two tests */
static int mixed(int x, int y) {
    int s = 0;
    if (x >= 0 && x < 16 && y >= 0 && y < 32) s += 1;
    if (x == 0 && y >= 0 && y < 4) s += 2;
    if (x < 16 && y < 16) s += 4;
    if (x == 0 || y == 0) s += 8;
    return s;
}
/* around: the neighbours inside the board, but not the cell itself */
static int around(int x, int y) {
    int n = 0;
    for (int dy = -1; dy <= 1; dy++)
        for (int dx = -1; dx <= 1; dx++) {
            if (dx == 0 && dy == 0) continue;
            if (inside(x + dx, y + dy)) n++;
        }
    return n;
}

int main(void) {
    int values[12] = {0, 1, -1, 7, 8, 15, 16, 31, 32, -16, 2147483647, -2147483647 - 1};
    int h = 0;
    for (int i = 0; i < 12; i++)
        for (int j = 0; j < 12; j++) {
            int x = values[i], y = values[j];
            h = h * 31 + inside(x, y) * 1000 + both_zero(x, y) * 100 + any_set(x, y, x - y) * 10 + mixed(x, y);
            h = h * 7 + three(x, y, values[(i + j) % 12]);
        }
    printf("%d\n", h);
    int s = 0;
    for (int i = 0; i < 200; i++) s = s * 3 + around(next(20) - 2, next(20) - 2);
    printf("%d %d %d %d\n", s, around(0, 0), around(15, 15), around(7, 7));
    printf("%d %d %d %d %d %d %d\n", 1, -2, 3, -4, 2147483647, -2147483647 - 1, -7);
    printf("%d %lld %d %lld %d %lld\n", -1, -1LL, 5, 4294967296LL, -300, -9000000000LL);
    printf("%u %x %d %c %d\n", 4294967295u, -1, 0, 65, -1);
    return 0;
}
