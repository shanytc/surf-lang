/* Floats printed with C's formats (see float_widths.sf) */
#include <stdio.h>
int main(void) {
    double x = 3.14159265358979;
    double y = -2.5e-7;
    float z = 1.25;
    printf("[%.2f] [%8.3f] [%-10.4f] [%+.1f] [%010.2f]\n", x, y, x, x, y);
    printf("[%e] [%.3e] [%+12.4E] [%g] [%G]\n", x, y, x, y, 1e20);
    printf("[%127.2f]\n", x);
    printf("[%128.2f]\n", y);
    printf("[%-130.5e]\n", x);
    printf("[%.30f] [%.60f]\n", x, y);
    printf("[%#.0f] [%#g] [%f]\n", x, y, (double)z);
    printf("[%5.1f] [%200.1f]\n", (double)z, (double)z);
    return 0;
}
