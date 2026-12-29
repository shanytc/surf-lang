#include <stdio.h>
static void show(float x) { printf("%.9g\n", x); }
static double both(float x, float y) { return (double)x + (double)y; }
static float cut(double x) { return (float)x; }
static float third(int n) { if (n > 5) return (float)(1.0 / 3.0); return third(n + 1); }
int main(void) {
    double d = 2.2;
    for (int i = 0; i < 2; i++) d *= 1.1;
    show(d); show(d * 3.0); show(2.7);
    printf("%.17g %.17g %.17g\n", both(d, 1.7), cut(d), third(0));
    float q = 1.9, x = 2.3, y = 2.9, w = d, g = 1.3;
    printf("%.17g %.17g %.17g %.17g %.17g\n", q, x, y, w, g);
}
