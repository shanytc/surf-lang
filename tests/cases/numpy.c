/* numpy.sf's twin: the same numbers, worked out with arrays */
#include <stdio.h>

static void made(double *out, int n) {
    for (int i = 0; i < n; i++) {
        out[i * 3] = i * 1.0;
        out[i * 3 + 1] = i + 0.5;
        out[i * 3 + 2] = 2.0;
    }
}

static double sum(const double *x, int n) {
    double t = 0.0;
    for (int k = 0; k < n; k++) t = t + x[k];
    return t;
}

int main(void) {
    double m[12], s[12], r[3], w[12], u[12], g[9], tmp[9];
    made(m, 4);
    double t = 0.0;
    for (int i = 0; i < 4; i++) t += sum(&m[i * 3], 3);
    printf("%.3f %.3f\n", t, sum(m, 12));
    double c = 0.0;
    for (int i = 0; i < 4; i++) c = c + m[i * 3 + 1];
    printf("%.3f %d\n", c, 4);
    for (int k = 0; k < 12; k++) s[k] = (m[k] - 1.0) * 2.0 + m[k] / 4.0;
    printf("%.4f\n", sum(s, 12));
    for (int j = 0; j < 3; j++) r[j] = 10.0 - m[6 + j];
    printf("%.3f %.3f\n", r[0], sum(r, 3));
    for (int k = 0; k < 12; k++) w[k] = m[k] + (k % 3 + 1.0);
    for (int k = 0; k < 12; k++) u[k] = (k % 3 + 1.0) - m[k];
    printf("%.3f %.3f\n", sum(w, 12), sum(u, 12));
    for (int i = 0; i < 4; i++) m[i * 3] = 7.0;
    for (int k = 3; k < 9; k++) m[k] = 0.5;
    m[1] = 3.0;
    m[2] = 4.0;
    printf("%.3f\n", sum(m, 12));
    int v[10];
    for (int k = 0; k < 10; k++) v[k] = k;
    for (int k = 0; k < 10; k += 3) v[k] = 0;
    v[1] = 5;
    v[2] = 6;
    int vs = 0;
    for (int k = 0; k < 10; k++) vs += v[k];
    printf("%d %d\n", vs, v[9]);
    for (int a = 0; a < 3; a++)
        for (int b = 0; b < 3; b++) {
            double x = 0.0;
            for (int i = 0; i < 4; i++) x = x + m[i * 3 + a] * m[i * 3 + b];
            g[a * 3 + b] = x;
        }
    printf("%.3f %.3f\n", g[0] + g[4] + g[8], g[1]);
    double k = 0.0;
    for (int n = 0; n < 50; n++) {
        made(tmp, 3);
        for (int q = 0; q < 9; q++) tmp[q] = tmp[q] * 2.0;
        k += sum(&tmp[3], 3);
    }
    printf("%.3f\n", k);
    return 0;
}
