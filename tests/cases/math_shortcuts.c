#include <math.h>
#include <stdbool.h>
#include <stdio.h>

volatile double zero = 0.0;

static double totals(bool show, int n) {
    double a = 0.0, b = 0.0;
    for (int i = 1; i <= n; i++) {
        a += i * 0.5;
        b += 1.0 / i;
    }
    if (show) printf("means %.6f %.6f\n", a / 12.0, b / 12.0);
    double kept = a / 12.0;
    a += 1.0;
    return kept + a / 12.0 + b / 12.0;
}

static double again(int n) {
    double sum = 0.0, all = 0.0;
    for (int i = 0; i < n; i++) {
        sum += i;
        all += sum / 7.0;
        printf("%.3f\n", sum / 7.0);
        all += sum / 7.0;
    }
    return all;
}

static double both(double x) {
    double s = sin(x), c = cos(x);
    if (x > 1.0) return s * c + cos(x);
    return s - c + sin(x);
}

static double bigger(double a, double b) { return a > b ? a : b; }
static double smaller(double a, double b) { return a < b ? a : b; }

int main(void) {
    printf("%.6f\n", totals(true, 40));
    printf("%.6f\n", totals(false, 9));
    printf("%d %d\n", (unsigned char)300, (signed char)200);
    printf("%.6f\n", again(4));
    for (int i = 0; i < 4; i++) printf("%.9f\n", both(0.4 * i));
    double huge = (zero + 1e308) * 10.0, nan = huge - huge;
    printf("%.1f %.1f %.1f %.1f\n", bigger(1.0, 2.0), bigger(nan, 2.0), smaller(3.0, 2.0), smaller(nan, 2.0));
    printf("%d %d\n", bigger(2.0, nan) == 2.0, smaller(2.0, nan) == 2.0);
    double z = zero;
    printf("%.1f %.1f %.1f %.1f\n", bigger(-z, z), bigger(z, -z), smaller(-z, z), smaller(z, -z));
    double x = 1234.5678;
    printf("%f|%.0f|%.1f|%.12f|%e|%.3e|%g|%.10g\n", x, x, x, x, x, x, x, x);
    printf("%+f|%+.2f|%F|%E|%G|%.15f|%.16f|%.17g\n", x, x, x, x, x * 1e9, x, x, x);
    printf("%d%% %f|%s|%f|%c|%f|%f\n", 7, -x, "text", x * 1e-9, 'q', -z, x * 1e20);
    printf("%f|%f|%f|%f|%f|%f\n", asin(0.5), acos(0.5), atan(2.0), hypot(3.0, 4.0), tanh(-0.5), log(10.0));
    printf("%f|%f|%f|%f|%f|%f\n", asin(-0.5), atan2(-1.0, -2.0), sinh(-1.0), expm1(-0.5), exp2(-3.0), pow(2.5, 3.5));
    return 0;
}
