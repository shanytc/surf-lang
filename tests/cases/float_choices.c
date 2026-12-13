/* A choice between two values by a comparison of floats (see float_choices.sf) */
#include <stdio.h>


static double pick(int which, double a, double b, double yes, double no) {
    if (which == 0) return a < b ? yes : no;
    if (which == 1) return a <= b ? yes : no;
    if (which == 2) return a > b ? yes : no;
    if (which == 3) return a >= b ? yes : no;
    if (which == 4) return a == b ? yes : no;
    return a != b ? yes : no;
}

static double sign(double x) {
    return x >= 0.0 ? 1.0 : -1.0;
}

int main(void) {
    double big = 1e308;
    double inf = big * 10.0;
    double nan = inf - inf;
    double values[7] = {1.0, 2.0, -3.5, 0.0, -0.0, 0.0, 0.0};
    values[5] = nan;
    values[6] = inf;
    for (int which = 0; which < 6; which++) {
        for (int i = 0; i < 7; i++) {
            for (int j = 0; j < 7; j++) printf("%g ", pick(which, values[i], values[j], 7.0, -0.0));
            printf("\n");
        }
    }
    for (int i = 0; i < 7; i++) printf("%g ", sign(values[i]));
    printf("\n");
    // the largest and the smallest, each kept in the variable it's chosen into
    double most = -inf, least = inf;
    double total = 0.0;
    for (int i = 0; i < 40; i++) {
        double x = (i * 37 % 23) - 11.5;
        most = x > most ? x : most;
        least = least < x ? least : x;
        total += x < 0.0 ? -x : x;
        total += x == 0.5 ? 100.0 : 0.25;
    }
    printf("%g %g %g\n", most, least, total);
    return 0;
}
