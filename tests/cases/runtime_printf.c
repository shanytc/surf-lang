/* Prints with floats through the runtime's printf (see runtime_printf.sf) */
#include <stdio.h>

int shown = 0;
static double noisy(double x) {
    shown++;
    printf("(noisy %.1f %d)", x, shown);
    return x * 2;
}

int main(void) {
    double x = 2.718281828459045, y = -0.000123;
    float z = 0.1;
    int n = -42;
    unsigned u = 4000000000u;
    const char *name = "pi";
    printf("%s=%.4f n=%d u=%u 100%%\n", name, x, n, u);
    printf("[%12.3f] [%-6d] [%.3s] [%e]\n", y, n, "abcdef", x * 1e10);
    printf("%f %f %g %G %.0f %+.2e\n", (double)z, z * 2.0, 1e-5, 2.5e300, 0.5, -x);
    printf("%d %.2f %d %.2f %d\n", 1, 1.005, 2, 2.675, 3);
    printf("%.3f\n", noisy(1.5));
    printf("[%.3f]\n", noisy(x));
    printf("%d\n", shown);
    printf("%x %X %o %5.1f%%\n", 255, 3054, 8, 99.44);
    for (int i = 0; i < 3; i++) printf("%d: %8.3f|%-8.2f|\n", i, x * i, y * i);
    return 0;
}
