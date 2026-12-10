/* Doubles two at a time (see double_lanes.sf) */
#include <stdio.h>

double m[64];

double total(double *x, int n) {
    double s = 0.0;
    for (int i = 0; i < n; i++) s = s * 0.75 + x[i] * (i % 5 + 1);
    return s;
}

void columns(double *d, int p, int q, double c, double s, int from, int rows) {
    for (int k = from; k < rows; k++) {
        double x = d[k * 8 + p], y = d[k * 8 + q];
        d[k * 8 + p] = c * x - s * y;
        d[k * 8 + q] = s * x + c * y;
    }
}

void rows(double *d, int p, int q, double c, double s, int from) {
    for (int k = from; k < 8; k++) {
        double x = d[p * 8 + k], y = d[q * 8 + k];
        d[p * 8 + k] = c * x - s * y;
        d[q * 8 + k] = s * x + c * y;
    }
}

void swap_rows(double *d, int k, int p) {
    for (int j = 0; j < 8; j++) {
        double t = d[k * 8 + j];
        d[k * 8 + j] = d[p * 8 + j];
        d[p * 8 + j] = t;
    }
}

void fill(double *v, int n, double x) {
    for (int i = 0; i < n; i++) v[i] = x;
}

void combine(double *t, double *a, double *b, int n, double k) {
    for (int i = 0; i < n; i++) t[i] = a[i] * k + b[i] - a[i] * b[i];
}

// (an array of the function's own, its indexes checked)
double own(int p, int q, int rows) {
    double u[56];
    for (int i = 0; i < 56; i++) u[i] = i * 0.375 - 7.0;
    for (int i = 0; i < rows; i++) {
        double up = u[i * 8 + p], uq = u[i * 8 + q];
        u[i * 8 + p] = 0.6 * up - 0.8 * uq;
        u[i * 8 + q] = 0.8 * up + 0.6 * uq;
    }
    return total(u, 56);
}

int main(void) {
    for (int i = 0; i < 64; i++) m[i] = i * 1.25 - 20.0;
    columns(m, 1, 5, 0.8, 0.6, 0, 8);
    printf("%.9f\n", total(m, 64));
    columns(m, 7, 0, 0.6, -0.8, 1, 8);
    printf("%.9f\n", total(m, 64));
    columns(m, 2, 2, 0.28, 0.96, 0, 7);
    printf("%.9f\n", total(m, 64));
    rows(m, 1, 4, 0.8, 0.6, 0);
    printf("%.9f\n", total(m, 64));
    rows(m, 6, 3, 0.96, 0.28, 3);
    printf("%.9f\n", total(m, 64));
    rows(m, 5, 5, 0.6, 0.8, 0);
    printf("%.9f\n", total(m, 64));
    swap_rows(m, 0, 7);
    swap_rows(m, 2, 2);
    printf("%.9f %.9f\n", total(m, 64), m[3]);
    double v[17];
    fill(v, 17, 2.5);
    fill(v, 4, -1.0);
    printf("%.9f\n", total(v, 17));
    double a[19], b[19], t[19];
    for (int i = 0; i < 19; i++) { a[i] = i * 0.5 - 3.0; b[i] = 9.0 - i * 0.25; }
    combine(t, a, b, 19, 1.5);
    printf("%.9f\n", total(t, 19));
    // (the result one element on from what's read: the loop reads what it wrote)
    combine(a + 1, a, b, 18, 0.5);
    printf("%.9f\n", total(a, 19));
    combine(b, b + 1, a, 18, 2.0);
    printf("%.9f\n", total(b, 19));
    printf("%.9f %.9f %.9f\n", own(1, 6, 7), own(0, 1, 6), own(3, 3, 5));
    return 0;
}
