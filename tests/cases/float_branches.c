/* Comparisons of floats deciding where the code goes (see float_branches.sf) */
#include <stdio.h>
#include <math.h>

static int count(double a, double b) {
    int n = 0;
    if (a < b) n += 1;
    if (a <= b) n += 10;
    if (a > b) n += 100;
    if (a >= b) n += 1000;
    if (a == b) n += 10000;
    if (a != b) n += 100000;
    if (!(a < b)) n += 1000000;
    if (a < b && b > 0.5) n += 10000000;
    return n;
}

int main(void) {
    double big = 1e308;
    double inf = big * 10.0;
    double nan = inf - inf;
    double values[7] = {1.0, 2.0, -3.5, 0.0, -0.0, 0.0, 0.0};
    values[5] = nan;
    values[6] = inf;
    for (int i = 0; i < 7; i++) {
        for (int j = 0; j < 7; j++) printf("%d ", count(values[i], values[j]));
        printf("\n");
    }
    double x = 1.0;
    int steps = 0;
    while (x < 1000.0) {
        x = x * 1.7 + 0.3;
        steps++;
    }
    double y = nan;
    int never = 0;
    while (y > 0.0 || y <= 0.0) {
        never++;
        break;
    }
    printf("%d %.3f %d\n", steps, x, never);
    return 0;
}
