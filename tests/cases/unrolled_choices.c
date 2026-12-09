/* Loops written out once for each round, each value chosen by a comparison of their counters
 * (see unrolled_choices.sf) */
#include <stdio.h>
static void identity(double *m) {
    for (int i = 0; i < 8; i++)
        for (int j = 0; j < 8; j++)
            m[i * 8 + j] = i == j ? 1.0 : 0.0;
}
int main(void) {
    double a[64];
    for (int k = 0; k < 64; k++) a[k] = 5.0;
    identity(&a[0]);
    double s = 0.0;
    for (int k = 0; k < 64; k++) s += a[k] * (k + 1);
    printf("%f\n", s);
    for (int k = 0; k < 16; k++) printf("%.0f ", a[k]);
    printf("\n");
    return 0;
}
