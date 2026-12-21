/* Numpy: the same work as numpy.sf, with each of numpy's functions it uses written by hand in C,
 * for any shape, each making its result as numpy's does: a table of measurements made up by a
 * random-number generator; its Gram matrix and that one's largest eigenvalue, by power iteration
 * on vectors; each row's projection on the direction found; the table centered and scaled, and a
 * row of numbers added to every row (broadcasting); each column's mean and spread, each row's
 * largest value and where it is, and the running sums of the rows' sums; slices with steps;
 * writes to a row, a column, a part of a row and every third value; and loops through a vector's
 * values and a matrix's rows.
 *
 *   build it:          gcc -O2 numpy.c -o numpy -lm
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what numpy.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). */
#include <math.h>
#include <stdio.h>

#ifdef DEMO
#define ROWS 12
#define COLS 5
#define STEPS 10
#else
#define ROWS 300
#define COLS 40
#define STEPS 60
#endif
#ifndef ROUNDS
#define ROUNDS 1
#endif

static unsigned seed = 2024;

/* a number from -1 to 1, in thousandths */
static double next(void) {
    seed = seed * 1664525 + 1013904223;
    return (double)((seed >> 8) % 2001) / 1000.0 - 1.0;
}

/* a checksum of a double: its value in millionths, rounded */
static int millionths(double x) {
    return (int)floor(x * 1e6 + 0.5);
}

/* out = m^T, m rows x cols */
static void np_transpose(double *out, const double *m, int rows, int cols) {
    for (int i = 0; i < rows; i++)
        for (int j = 0; j < cols; j++) out[j * rows + i] = m[i * cols + j];
}

/* out = a b, a rows x n, b n x cols */
static void np_matmul(double *out, const double *a, const double *b, int rows, int n, int cols) {
    for (int i = 0; i < rows; i++)
        for (int j = 0; j < cols; j++) {
            double sum = 0.0;
            for (int k = 0; k < n; k++) sum = sum + a[i * n + k] * b[k * cols + j];
            out[i * cols + j] = sum;
        }
}

/* out = m v, m rows x n */
static void np_matvec(double *out, const double *m, const double *v, int rows, int n) {
    for (int i = 0; i < rows; i++) {
        double sum = 0.0;
        for (int k = 0; k < n; k++) sum = sum + m[i * n + k] * v[k];
        out[i] = sum;
    }
}

static double np_dot(const double *a, const double *b, int n) {
    double sum = 0.0;
    for (int k = 0; k < n; k++) sum = sum + a[k] * b[k];
    return sum;
}

static double np_norm(const double *v, int n) {
    double total = 0.0;
    for (int k = 0; k < n; k++) {
        double x = fabs(v[k]);
        total = total + x * x;
    }
    return sqrt(total);
}

/* numpy's sum of n values next to each other: below 8 one after another; up to 128 eight running
 * sums of every eighth value, added as a tree, then the rest; above that cut in two at a multiple
 * of 8, each half summed so */
static double np_pairwise(const double *a, int n) {
    if (n < 8) {
        double s = 0.0;
        for (int k = 0; k < n; k++) s = s + a[k];
        return s;
    }
    if (n <= 128) {
        double r[8];
        int i;
        for (int j = 0; j < 8; j++) r[j] = a[j];
        for (i = 8; i < n - n % 8; i += 8)
            for (int j = 0; j < 8; j++) r[j] = r[j] + a[i + j];
        double s = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for (; i < n; i++) s = s + a[i];
        return s;
    }
    int half = n / 2;
    half -= half % 8;
    return np_pairwise(a, half) + np_pairwise(a + half, n - half);
}

/* numpy's sum: from 0, in blocks of 8192 values (its buffer's), each summed pairwise */
static double np_sum(const double *v, int n) {
    double total = 0.0;
    for (int at = 0; at < n; at += 8192) total = total + np_pairwise(v + at, n - at < 8192 ? n - at : 8192);
    return total;
}

/* out = m.mean(axis=0): each column's values added one after another (numpy's, down a column) */
static void np_mean_columns(double *out, const double *m, int rows, int cols) {
    for (int j = 0; j < cols; j++) {
        double s = 0.0;
        for (int i = 0; i < rows; i++) s = s + m[i * cols + j];
        out[j] = s / rows;
    }
}

/* out = m.std(axis=0): each column's distances from its mean, squared, added the same way */
static void np_std_columns(double *out, const double *m, int rows, int cols) {
    np_mean_columns(out, m, rows, cols);
    for (int j = 0; j < cols; j++) {
        double s = 0.0;
        for (int i = 0; i < rows; i++) {
            double d = m[i * cols + j] - out[j];
            s = s + d * d;
        }
        out[j] = sqrt(s / rows);
    }
}

/* each row's largest value (m.max(axis=1)) and the first place it's at (m.argmax(axis=1)) */
static void np_max_rows(double *best, long long *at, const double *m, int rows, int cols) {
    for (int i = 0; i < rows; i++) {
        double b = m[i * cols];
        long long k = 0;
        for (int j = 1; j < cols; j++)
            if (m[i * cols + j] > b) {
                b = m[i * cols + j];
                k = j;
            }
        best[i] = b;
        at[i] = k;
    }
}

static double np_max(const double *v, int n) {
    double b = v[0];
    for (int k = 1; k < n; k++)
        if (v[k] > b) b = v[k];
    return b;
}

/* out = v.cumsum() */
static void np_cumsum(double *out, const double *v, int n) {
    double total = 0.0;
    for (int k = 0; k < n; k++) {
        total = total + v[k];
        out[k] = total;
    }
}

static double np_mean(const double *v, int n) {
    return np_sum(v, n) / n;
}

/* out = v / x */
static void np_divide(double *out, const double *v, int n, double x) {
    for (int k = 0; k < n; k++) out[k] = v[k] / x;
}

/* out = v - x */
static void np_subtract(double *out, const double *v, int n, double x) {
    for (int k = 0; k < n; k++) out[k] = v[k] - x;
}

/* out = v * x */
static void np_multiply(double *out, const double *v, int n, double x) {
    for (int k = 0; k < n; k++) out[k] = v[k] * x;
}

/* out = m + row, the row added to each of m's rows (broadcasting) */
static void np_add_row(double *out, const double *m, const long long *row, int rows, int cols) {
    for (int i = 0; i < rows; i++)
        for (int j = 0; j < cols; j++) out[i * cols + j] = m[i * cols + j] + (double)row[j];
}

/* out = m[r0:r1:rs, c0:c1:cs] (bounds in range, steps above 0), its number of values */
static int np_slice(double *out, const double *m, int cols, int r0, int r1, int rs, int c0, int c1, int cs) {
    int n = 0;
    for (int i = r0; i < r1; i += rs)
        for (int j = c0; j < c1; j += cs) out[n++] = m[i * cols + j];
    return n;
}

/* out = v[::-1] */
static void np_reversed(double *out, const double *v, int n) {
    for (int k = 0; k < n; k++) out[k] = v[n - 1 - k];
}

static void np_arange(long long *out, int n) {
    for (int k = 0; k < n; k++) out[k] = k;
}

static void np_linspace(double *out, double start, double stop, int n) {
    double step = (stop - start) / (n - 1);
    for (int k = 0; k < n; k++) out[k] = k * step + start;
    out[n - 1] = stop;
}

static double x[ROWS * COLS], xt[COLS * ROWS], g[COLS * COLS], t[ROWS * COLS], u[ROWS * COLS];
static double v[COLS], w[COLS], p[ROWS], q[ROWS], row[COLS], means[COLS], spread[COLS], best[ROWS], sums[ROWS];
static long long ar[COLS], at[ROWS];

static int table(int show) {
    for (int i = 0; i < ROWS; i++)
        for (int j = 0; j < COLS; j++) x[i * COLS + j] = next();

    /* the Gram matrix, its largest eigenvalue, and each row's projection on its direction */
    np_transpose(xt, x, ROWS, COLS);
    np_matmul(g, xt, x, COLS, ROWS, COLS);
    for (int k = 0; k < COLS; k++) v[k] = 1.0;
    for (int k = 0; k < STEPS; k++) {
        np_matvec(w, g, v, COLS, COLS);
        np_divide(v, w, COLS, np_norm(w, COLS));
    }
    np_matvec(w, g, v, COLS, COLS);
    double largest = np_dot(v, w, COLS);
    np_matvec(p, x, v, ROWS, COLS);
    int positive = 0;
    for (int k = 0; k < ROWS; k++)
        if (p[k] > 0.0) positive++;
    if (show) printf("largest eigenvalue %.6f, %d of %d projections above 0\n", largest, positive, ROWS);

    /* centered and scaled; a row of numbers added to each row */
    double mean = np_mean(x, ROWS * COLS);
    np_subtract(t, x, ROWS * COLS, mean);
    np_multiply(u, t, ROWS * COLS, 2.5);
    double centered = np_sum(u, ROWS * COLS);
    np_arange(ar, COLS);
    np_add_row(t, x, ar, ROWS, COLS);
    if (show) printf("mean %.6f, centered %.6f, shifted %.6f\n", mean, centered, np_sum(t, ROWS * COLS));

    /* each column's mean and spread, each row's largest value and where it is, running sums */
    np_mean_columns(means, x, ROWS, COLS);
    np_std_columns(spread, x, ROWS, COLS);
    np_max_rows(best, at, x, ROWS, COLS);
    for (int i = 0; i < ROWS; i++) sums[i] = np_sum(&x[i * COLS], COLS);
    np_cumsum(q, sums, ROWS);
    long long at_sum = 0;
    for (int i = 0; i < ROWS; i++) at_sum += at[i];
    double widest = np_max(spread, COLS);
    if (show) printf("columns %.6f (spread up to %.6f), row maxima %.6f at %lld, running %.6f\n", np_sum(means, COLS), widest, np_mean(best, ROWS), at_sum, q[ROWS - 1]);

    /* slices with steps */
    double corners = np_sum(t, np_slice(t, x, COLS, 0, ROWS, 2, 1, COLS, 2));
    double band = np_sum(t, np_slice(t, x, COLS, 1, 4, 1, 0, COLS, 1));
    band = band + np_sum(t, np_slice(t, x, COLS, 0, ROWS, 1, COLS - 1, COLS, 1));
    np_reversed(q, p, ROWS);
    double last = q[0];
    if (show) printf("corners %.6f, band %.6f, last projection %.6f\n", corners, band, last);

    /* writes */
    np_linspace(row, -1.0, 1.0, COLS);
    for (int j = 0; j < COLS; j++) x[j] = row[j];
    for (int i = 0; i < ROWS; i++) x[i * COLS] = 0.5;
    for (int j = 0; j < COLS; j++) row[j] = x[2 * COLS + j] + x[COLS + j];
    for (int j = 0; j < COLS; j++) x[2 * COLS + j] = row[j];
    for (int j = 1; j < 3; j++) x[3 * COLS + j] = 9.0;
    for (int k = 0; k < ROWS; k += 3) p[k] = 0.0;
    int above = 0;
    for (int i = 0; i < ROWS; i++)
        if (np_sum(&x[i * COLS], COLS) > 0.0) above++;
    double total = np_sum(x, ROWS * COLS);
    if (show) printf("after the writes %.6f (projections %.6f), %d of %d rows above 0\n", total, np_sum(p, ROWS), above, ROWS);
    return millionths(largest) + millionths(total) + millionths(widest) + positive + above + (int)at_sum;
}

int main(void) {
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) {
        seed = 2024;
        checksum = table(round == ROUNDS - 1);
    }
    printf("Checksum %d\n", checksum);
    return 0;
}
