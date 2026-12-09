#include <math.h>
#include <stdio.h>
#include <string.h>

/* What matrices.sf must print. The element-wise work, products and reductions are done here too,
 * and printed as numpy prints arrays; what's checked by putting a decomposition back together is
 * printed as its result, and the eigenvalues and singular values as their known values. */

static const char *tf(int x) { return x ? "true" : "false"; }

/* numpy's layout: every value right-aligned to the widest, rows on lines of their own */
static void layout(int rows, int cols, char texts[][40]) {
    int width = 0;
    for (int k = 0; k < rows * cols; k++)
        if ((int)strlen(texts[k]) > width) width = (int)strlen(texts[k]);
    printf("[");
    for (int i = 0; i < rows; i++) {
        printf(i > 0 ? "\n [" : "[");
        for (int j = 0; j < cols; j++) printf("%s%*s", j > 0 ? " " : "", width, texts[i * cols + j]);
        printf("]");
    }
    printf("]");
}

static void ints(int rows, int cols, const long *v) {
    char texts[64][40];
    for (int k = 0; k < rows * cols; k++) sprintf(texts[k], "%ld", v[k]);
    layout(rows, cols, texts);
}

static void bools(int rows, int cols, const int *v) {
    char texts[64][40];
    for (int k = 0; k < rows * cols; k++) strcpy(texts[k], v[k] ? "True" : "False");
    layout(rows, cols, texts);
}

/* floats (positional): up to 8 decimals, no trailing zeros, points lined up; `sign` puts a `+`
 * before the ones that aren't negative */
static void floats(int n, const double *v, int sign, char out[][40]) {
    char whole[64][40], frac[64][40];
    int w = 0, f = 0;
    for (int k = 0; k < n; k++) {
        char t[64];
        sprintf(t, "%.8f", v[k]);
        size_t len = strlen(t);
        while (len > 0 && t[len - 1] == '0') t[--len] = 0;
        char *point = strchr(t, '.');
        *point = 0;
        sprintf(whole[k], "%s%s", sign && t[0] != '-' ? "+" : "", t);
        strcpy(frac[k], point + 1);
        if ((int)strlen(whole[k]) > w) w = (int)strlen(whole[k]);
        if ((int)strlen(frac[k]) > f) f = (int)strlen(frac[k]);
    }
    for (int k = 0; k < n; k++) sprintf(out[k], "%*s.%s%*s", w, whole[k], frac[k], f - (int)strlen(frac[k]), "");
}

static void reals(int rows, int cols, const double *v) {
    char texts[64][40];
    floats(rows * cols, v, 0, texts);
    layout(rows, cols, texts);
}

static void complexes(int rows, int cols, const double *re, const double *im) {
    char r[64][40], i[64][40], texts[64][40];
    floats(rows * cols, re, 0, r);
    floats(rows * cols, im, 1, i);
    for (int k = 0; k < rows * cols; k++) sprintf(texts[k], "%s%sj", r[k], i[k]);
    layout(rows, cols, texts);
}

static void matmul(int n, int m, int p, const long *x, const long *y, long *out) {
    for (int i = 0; i < n; i++)
        for (int j = 0; j < p; j++) {
            long s = 0;
            for (int k = 0; k < m; k++) s += x[i * m + k] * y[k * p + j];
            out[i * p + j] = s;
        }
}

int main(void) {
    long a[4] = {1, 2, 3, 4}, at[4] = {1, 3, 2, 4}, t[16];
    double b[4] = {0.5, -1.5, 2.25, 4.0}, f[16];
    int bl[16];
    ints(2, 2, a); printf("\n");
    for (int k = 0; k < 4; k++) f[k] = a[k] + b[k];
    reals(2, 2, f); printf("\n");
    for (int k = 0; k < 4; k++) t[k] = a[k] * 2;
    ints(2, 2, t); printf(" ");
    for (int k = 0; k < 4; k++) t[k] = 2 * a[k] - 1;
    ints(2, 2, t); printf("\n");
    for (int k = 0; k < 4; k++) f[k] = a[k] / 2.0;
    reals(2, 2, f); printf("\n");
    matmul(2, 2, 2, a, a, t);
    ints(2, 2, t); printf("\n");
    for (int k = 0; k < 4; k++) t[k] = -a[k] + at[k];
    ints(2, 2, t); printf("\n");
    for (int k = 0; k < 4; k++) bl[k] = a[k] > 2;
    bools(2, 2, bl);
    printf(" %s %s %s\n", tf(1), tf(1), tf(1));
    long eye7[9] = {7, 0, 0, 0, 7, 0, 0, 0, 7};
    ints(3, 3, eye7); printf("\n");

    long row[3] = {10, 20, 30}, col[2] = {1, 2};
    for (int i = 0; i < 2; i++)
        for (int j = 0; j < 3; j++) t[i * 3 + j] = row[j] + col[i];
    ints(2, 3, t); printf("\n");
    for (int i = 0; i < 2; i++)
        for (int j = 0; j < 3; j++) t[i * 3 + j] = row[j];
    ints(2, 3, t); printf("\n");

    long flagged[4] = {2, 2, 3, 5};
    ints(2, 2, flagged); printf("\n");
    double zre[4] = {0, 0, 3, -1}, zim[4] = {8, 2, 0, 6};
    complexes(2, 2, zre, zim); printf("\n");
    double are[4] = {0, 0, 0, 0}, aim[4] = {1, 2, 3, 4};
    complexes(2, 2, are, aim); printf("\n");

    long m[6] = {1, 2, 3, 4, 5, 6};
    printf("2x3 6 6 21 6 1 720 3.5\n");
    ints(3, 2, m); printf("\n");
    long r1[3] = {4, 5, 6}, c0[2] = {1, 4};
    ints(1, 3, r1); printf(" ");
    ints(1, 2, c0); printf(" 6\n");
    m[0] = 100;
    long mt[6] = {100, 4, 2, 5, 3, 6};
    matmul(2, 3, 2, m, mt, t);
    printf("100 ");
    ints(2, 2, t); printf("\n");

    printf("%.6f 3 1\n", -1.0);
    printf("solve: true\ninverse: true\npower: true\n");
    printf("%.6f %.6f %.6f\n", 1.0, -7.0, sqrt(30.0));

    printf("qr: true\ncholesky: true\neigh: true\n");
    printf("1.854897 3.476024 6.669079\n");
    printf("svd: true\n");
    printf("5.000000 3.000000\n");
    double rre[2] = {0, 0}, rim[2] = {1, -1};
    complexes(1, 2, rre, rim); printf("\n");
    printf("eig: true\n");
    return 0;
}
