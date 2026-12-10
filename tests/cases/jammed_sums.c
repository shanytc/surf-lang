/* Sums of rounds done four at once (see jammed_sums.sf) */
#include <stdio.h>

double da[100];
double db[100];
double dc[100];
int ia[100];
int ib[100];
int ic[100];

void multiply(double *c, double *a, double *b, int n) {
    for (int i = 0; i < n; i++)
        for (int j = 0; j < n; j++) {
            double sum = 0.0;
            for (int k = 0; k < n; k++) sum += a[i * n + k] * b[k * n + j];
            c[i * n + j] = sum;
        }
}

void multiply_ints(int *c, int *a, int *b, int n) {
    for (int i = 0; i < n; i++)
        for (int j = 0; j < n; j++) {
            int sum = 7;
            for (int k = 0; k < n; k++) sum = sum + a[i * n + k] * b[k * n + j];
            c[i * n + j] = sum;
        }
}

double rows(double *a, double *v, int n, int from) {
    double w[16];
    for (int i = 0; i < 16; i++) w[i] = 0.0;
    for (int i = from; i < n; i++) {
        double sum = 1.5;
        for (int j = 1; j <= n - 1; j++) sum = sum + a[i * n + j] * v[j] - v[j - 1];
        w[i] = sum;
    }
    double s = 0.0;
    for (int i = 0; i < 16; i++) s = s * 0.5 + w[i];
    return s;
}

double backwards(double *a, int n) {
    double t = 0.0;
    double out[16];
    for (int j = 0; j < n; j++) {
        double sum = 0.0;
        for (int k = 0; k < n; k++) sum += a[(n - 1 - k) * n + j] * (k + 1);
        out[j] = sum;
    }
    for (int j = 0; j < n; j++) t = t * 0.75 + out[j];
    return t;
}

// (a checked index into an array of the function's own, as power iteration has it)
double power(double *a, double *v, int n) {
    double w[12];
    for (int i = 0; i < 12; i++) w[i] = 0.5;
    for (int i = 0; i < n; i++) {
        double sum = 0.0;
        for (int j = 0; j < n; j++) sum += a[i * n + j] * v[j];
        w[i] = sum;
    }
    double s = 0.0;
    for (int i = 0; i < 12; i++) s = s * 0.5 + w[i];
    return s;
}

double check(double *x, int n) {
    double s = 0.0;
    for (int i = 0; i < n; i++) s = s * 0.9 + x[i];
    return s;
}

int check_ints(int *x, int n) {
    int s = 0;
    for (int i = 0; i < n; i++) s = s * 31 + x[i];
    return s;
}

int main(void) {
    for (int i = 0; i < 100; i++) {
        da[i] = (i % 13) * 0.5 - 2.25;
        db[i] = (i % 7) * 1.25 - 3.0;
        ia[i] = (i * 2654435) % 100003 - 50000;
        ib[i] = (i * 40503) % 65521 - 30000;
    }
    for (int n = 1; n <= 10; n++) {
        multiply(dc, da, db, n);
        multiply_ints(ic, ia, ib, n);
        printf("%d: %.9f %d\n", n, check(dc, n * n), check_ints(ic, n * n));
    }
    // (into an array read: as the loop does it, a round at a time)
    for (int i = 0; i < 100; i++) dc[i] = da[i];
    multiply(dc, dc, db, 7);
    printf("%.9f\n", check(dc, 49));
    for (int i = 0; i < 100; i++) dc[i] = db[i];
    multiply(dc + 3, da, dc, 6);
    printf("%.9f\n", check(dc, 60));
    for (int i = 0; i < 100; i++) ic[i] = ib[i];
    multiply_ints(ic, ia, ic, 9);
    printf("%d\n", check_ints(ic, 81));
    printf("%.9f %.9f %.9f %.9f\n", rows(da, db, 9, 0), rows(da, db, 9, 2), rows(da, db, 3, 0), rows(da, db, 10, 7));
    printf("%.9f %.9f %.9f\n", backwards(da, 9), backwards(db, 4), backwards(da, 2));
    printf("%.9f %.9f %.9f\n", power(da, db, 12), power(db, da, 9), power(da, da, 3));
    return 0;
}
