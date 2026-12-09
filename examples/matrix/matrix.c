/* Matrix: linear algebra in C, the same program as matrix.sf, to compare the two compilers' speed
 * as well as their size, on doubles. Square matrices of N x N, each a flat array (row by row):
 * sums, scaling, transposes, products (one value at a time, and row by row, kinder to the
 * cache), the identity and the trace; the determinant, the LU decomposition, solving A x = b and
 * the inverse (Gauss-Jordan), each with partial pivoting; the largest eigenvalue (power
 * iteration) and all of a symmetric matrix's eigenvalues and eigenvectors (Jacobi's method); the
 * QR decomposition (Householder), Cholesky's, the rank, and the singular values (one-sided
 * Jacobi). Each result is checked by putting it back together (A x - b, A A^-1 - I, Q R - A, ...).
 *
 *   run it:            gcc -o matrix matrix.c -lm && ./matrix
 *   for timing:        gcc -DROUNDS=5 ...   (all of it 5 times, printed once)
 *
 * What it prints must be exactly what matrix.sf's does (tests/demos.rs checks it, with DEMO
 * defined: the same work, smaller). The same operations in the same order give the same doubles
 * in both. */
#include <stdio.h>
#include <math.h>

#ifdef DEMO
#define N 8
#else
#define N 60
#endif
#define SWEEPS 30
#define POWER_STEPS 200
#ifndef ROUNDS
#define ROUNDS 1
#endif
#define AT(m, i, j) m[(i) * N + (j)]

int seed = 12345;

/* a number from -1 to 1, in thousandths */
static double next(void) {
    seed = (seed * 1103 + 12345) % 1000003;
    return (seed % 2001 - 1000) / 1000.0;
}

static void random_matrix(double *m) {
    for (int i = 0; i < N * N; i++) m[i] = next();
}

static void copy(double *to, const double *from) {
    for (int i = 0; i < N * N; i++) to[i] = from[i];
}

static void identity(double *m) {
    for (int i = 0; i < N; i++)
        for (int j = 0; j < N; j++) AT(m, i, j) = i == j ? 1.0 : 0.0;
}

static void add(double *c, const double *a, const double *b) {
    for (int i = 0; i < N * N; i++) c[i] = a[i] + b[i];
}

static void subtract(double *c, const double *a, const double *b) {
    for (int i = 0; i < N * N; i++) c[i] = a[i] - b[i];
}

static void scale(double *c, const double *a, double k) {
    for (int i = 0; i < N * N; i++) c[i] = a[i] * k;
}

static void transpose(double *t, const double *a) {
    for (int i = 0; i < N; i++)
        for (int j = 0; j < N; j++) AT(t, j, i) = AT(a, i, j);
}

/* each value as a sum over a row and a column */
static void multiply(double *c, const double *a, const double *b) {
    for (int i = 0; i < N; i++)
        for (int j = 0; j < N; j++) {
            double sum = 0.0;
            for (int k = 0; k < N; k++) sum += AT(a, i, k) * AT(b, k, j);
            AT(c, i, j) = sum;
        }
}

/* a row of the product at a time: the same sums, in the same order, reading memory in order */
static void multiply_rows(double *c, const double *a, const double *b) {
    for (int i = 0; i < N * N; i++) c[i] = 0.0;
    for (int i = 0; i < N; i++)
        for (int k = 0; k < N; k++) {
            double aik = AT(a, i, k);
            for (int j = 0; j < N; j++) AT(c, i, j) += aik * AT(b, k, j);
        }
}

static double trace(const double *a) {
    double sum = 0.0;
    for (int i = 0; i < N; i++) sum += AT(a, i, i);
    return sum;
}

static double total(const double *a) {
    double sum = 0.0;
    for (int i = 0; i < N * N; i++) sum += a[i];
    return sum;
}

/* the largest difference between two matrices' values */
static double largest_difference(const double *a, const double *b) {
    double most = 0.0;
    for (int i = 0; i < N * N; i++) {
        double d = fabs(a[i] - b[i]);
        if (d > most) most = d;
    }
    return most;
}

/* how far from the identity */
static double off_identity(const double *a) {
    double id[N * N];
    identity(id);
    return largest_difference(a, id);
}

/* L and U in one matrix (L's ones not kept), rows swapped as `order` says; the sign of the swaps */
static double lu(double *m, int *order) {
    double sign = 1.0;
    for (int i = 0; i < N; i++) order[i] = i;
    for (int k = 0; k < N; k++) {
        int pivot = k;
        for (int i = k + 1; i < N; i++)
            if (fabs(AT(m, i, k)) > fabs(AT(m, pivot, k))) pivot = i;
        if (pivot != k) {
            for (int j = 0; j < N; j++) {
                double t = AT(m, k, j);
                AT(m, k, j) = AT(m, pivot, j);
                AT(m, pivot, j) = t;
            }
            int t = order[k];
            order[k] = order[pivot];
            order[pivot] = t;
            sign = -sign;
        }
        for (int i = k + 1; i < N; i++) {
            AT(m, i, k) /= AT(m, k, k);
            for (int j = k + 1; j < N; j++) AT(m, i, j) -= AT(m, i, k) * AT(m, k, j);
        }
    }
    return sign;
}

static double determinant(const double *a) {
    double m[N * N];
    int order[N];
    copy(m, a);
    double det = lu(m, order);
    for (int i = 0; i < N; i++) det *= AT(m, i, i);
    return det;
}

/* A x = b, from A's LU decomposition */
static void solve(double *x, const double *m, const int *order, const double *b) {
    for (int i = 0; i < N; i++) {
        double sum = b[order[i]];
        for (int j = 0; j < i; j++) sum -= AT(m, i, j) * x[j];
        x[i] = sum;
    }
    for (int i = N - 1; i >= 0; i--) {
        double sum = x[i];
        for (int j = i + 1; j < N; j++) sum -= AT(m, i, j) * x[j];
        x[i] = sum / AT(m, i, i);
    }
}

/* Gauss-Jordan: [A | I] made into [I | A^-1] */
static void inverse(double *inv, const double *a) {
    double m[N * N];
    copy(m, a);
    identity(inv);
    for (int k = 0; k < N; k++) {
        int pivot = k;
        for (int i = k + 1; i < N; i++)
            if (fabs(AT(m, i, k)) > fabs(AT(m, pivot, k))) pivot = i;
        for (int j = 0; j < N; j++) {
            double t = AT(m, k, j);
            AT(m, k, j) = AT(m, pivot, j);
            AT(m, pivot, j) = t;
            t = AT(inv, k, j);
            AT(inv, k, j) = AT(inv, pivot, j);
            AT(inv, pivot, j) = t;
        }
        double p = AT(m, k, k);
        for (int j = 0; j < N; j++) {
            AT(m, k, j) /= p;
            AT(inv, k, j) /= p;
        }
        for (int i = 0; i < N; i++) {
            if (i == k) continue;
            double f = AT(m, i, k);
            for (int j = 0; j < N; j++) {
                AT(m, i, j) -= f * AT(m, k, j);
                AT(inv, i, j) -= f * AT(inv, k, j);
            }
        }
    }
}

/* the largest eigenvalue (by size) of a, and its vector, by power iteration */
static double power_iteration(const double *a, double *v) {
    double w[N];
    double lambda = 0.0;
    for (int i = 0; i < N; i++) v[i] = 1.0;
    for (int step = 0; step < POWER_STEPS; step++) {
        for (int i = 0; i < N; i++) {
            double sum = 0.0;
            for (int j = 0; j < N; j++) sum += AT(a, i, j) * v[j];
            w[i] = sum;
        }
        double norm = 0.0;
        for (int i = 0; i < N; i++) norm += w[i] * w[i];
        norm = sqrt(norm);
        lambda = 0.0;
        for (int i = 0; i < N; i++) lambda += v[i] * w[i];
        for (int i = 0; i < N; i++) v[i] = w[i] / norm;
    }
    return lambda;
}

/* a symmetric matrix's eigenvalues (on d's diagonal) and eigenvectors (v's columns): Jacobi's
 * rotations, each making one value off the diagonal 0, sweep after sweep */
static void jacobi(double *d, double *v, const double *s) {
    copy(d, s);
    identity(v);
    for (int sweep = 0; sweep < SWEEPS; sweep++) {
        double off = 0.0;
        for (int p = 0; p < N; p++)
            for (int q = p + 1; q < N; q++) off += AT(d, p, q) * AT(d, p, q);
        if (off < 1e-22) break;
        for (int p = 0; p < N; p++)
            for (int q = p + 1; q < N; q++) {
                if (fabs(AT(d, p, q)) < 1e-300) continue;
                double theta = (AT(d, q, q) - AT(d, p, p)) / (2.0 * AT(d, p, q));
                double t = (theta >= 0.0 ? 1.0 : -1.0) / (fabs(theta) + sqrt(theta * theta + 1.0));
                double c = 1.0 / sqrt(t * t + 1.0);
                double sn = t * c;
                for (int k = 0; k < N; k++) {
                    double dkp = AT(d, k, p), dkq = AT(d, k, q);
                    AT(d, k, p) = c * dkp - sn * dkq;
                    AT(d, k, q) = sn * dkp + c * dkq;
                }
                for (int k = 0; k < N; k++) {
                    double dpk = AT(d, p, k), dqk = AT(d, q, k);
                    AT(d, p, k) = c * dpk - sn * dqk;
                    AT(d, q, k) = sn * dpk + c * dqk;
                }
                for (int k = 0; k < N; k++) {
                    double vkp = AT(v, k, p), vkq = AT(v, k, q);
                    AT(v, k, p) = c * vkp - sn * vkq;
                    AT(v, k, q) = sn * vkp + c * vkq;
                }
            }
    }
}

/* Householder: A = Q R, Q's columns orthonormal, R upper triangular */
static void qr(double *q, double *r, const double *a) {
    double u[N];
    copy(r, a);
    identity(q);
    for (int k = 0; k < N - 1; k++) {
        double norm = 0.0;
        for (int i = k; i < N; i++) norm += AT(r, i, k) * AT(r, i, k);
        norm = sqrt(norm);
        if (norm == 0.0) continue;
        double alpha = AT(r, k, k) > 0.0 ? -norm : norm;
        for (int i = 0; i < N; i++) u[i] = i < k ? 0.0 : AT(r, i, k);
        u[k] -= alpha;
        double uu = 0.0;
        for (int i = k; i < N; i++) uu += u[i] * u[i];
        if (uu == 0.0) continue;
        /* R = H R and Q = Q H, H = I - 2 u u^T / (u^T u) */
        for (int j = 0; j < N; j++) {
            double dot = 0.0;
            for (int i = k; i < N; i++) dot += u[i] * AT(r, i, j);
            double f = 2.0 * dot / uu;
            for (int i = k; i < N; i++) AT(r, i, j) -= f * u[i];
        }
        for (int i = 0; i < N; i++) {
            double dot = 0.0;
            for (int j = k; j < N; j++) dot += AT(q, i, j) * u[j];
            double f = 2.0 * dot / uu;
            for (int j = k; j < N; j++) AT(q, i, j) -= f * u[j];
        }
    }
}

/* Cholesky: a symmetric positive definite A = L L^T; 0 if A isn't one */
static int cholesky(double *l, const double *a) {
    for (int i = 0; i < N * N; i++) l[i] = 0.0;
    for (int j = 0; j < N; j++) {
        double sum = AT(a, j, j);
        for (int k = 0; k < j; k++) sum -= AT(l, j, k) * AT(l, j, k);
        if (sum <= 0.0) return 0;
        AT(l, j, j) = sqrt(sum);
        for (int i = j + 1; i < N; i++) {
            double s = AT(a, i, j);
            for (int k = 0; k < j; k++) s -= AT(l, i, k) * AT(l, j, k);
            AT(l, i, j) = s / AT(l, j, j);
        }
    }
    return 1;
}

/* how many rows are independent: rows reduced, a value below `tolerance` counting as 0 */
static int rank(const double *a, double tolerance) {
    double m[N * N];
    copy(m, a);
    int r = 0;
    for (int col = 0; col < N && r < N; col++) {
        int pivot = r;
        for (int i = r + 1; i < N; i++)
            if (fabs(AT(m, i, col)) > fabs(AT(m, pivot, col))) pivot = i;
        if (fabs(AT(m, pivot, col)) < tolerance) continue;
        for (int j = 0; j < N; j++) {
            double t = AT(m, r, j);
            AT(m, r, j) = AT(m, pivot, j);
            AT(m, pivot, j) = t;
        }
        for (int i = r + 1; i < N; i++) {
            double f = AT(m, i, col) / AT(m, r, col);
            for (int j = col; j < N; j++) AT(m, i, j) -= f * AT(m, r, j);
        }
        r++;
    }
    return r;
}

/* singular values, largest first (one-sided Jacobi: columns of U = A V made orthogonal, two at a
 * time; their lengths are the values), and V */
static void svd(double *values, double *v, const double *a) {
    double u[N * N];
    copy(u, a);
    identity(v);
    for (int sweep = 0; sweep < SWEEPS; sweep++) {
        double off = 0.0;
        for (int p = 0; p < N; p++)
            for (int q = p + 1; q < N; q++) {
                double alpha = 0.0, beta = 0.0, gamma = 0.0;
                for (int i = 0; i < N; i++) {
                    alpha += AT(u, i, p) * AT(u, i, p);
                    beta += AT(u, i, q) * AT(u, i, q);
                    gamma += AT(u, i, p) * AT(u, i, q);
                }
                if (fabs(gamma) < 1e-300) continue;
                double measure = fabs(gamma) / sqrt(alpha * beta);
                if (measure > off) off = measure;
                double zeta = (beta - alpha) / (2.0 * gamma);
                double t = (zeta >= 0.0 ? 1.0 : -1.0) / (fabs(zeta) + sqrt(zeta * zeta + 1.0));
                double c = 1.0 / sqrt(t * t + 1.0);
                double s = c * t;
                for (int i = 0; i < N; i++) {
                    double up = AT(u, i, p), uq = AT(u, i, q);
                    AT(u, i, p) = c * up - s * uq;
                    AT(u, i, q) = s * up + c * uq;
                    double vp = AT(v, i, p), vq = AT(v, i, q);
                    AT(v, i, p) = c * vp - s * vq;
                    AT(v, i, q) = s * vp + c * vq;
                }
            }
        if (off < 1e-15) break;
    }
    for (int j = 0; j < N; j++) {
        double sum = 0.0;
        for (int i = 0; i < N; i++) sum += AT(u, i, j) * AT(u, i, j);
        values[j] = sqrt(sum);
    }
    /* largest first */
    for (int i = 1; i < N; i++)
        for (int j = i; j > 0 && values[j] > values[j - 1]; j--) {
            double t = values[j];
            values[j] = values[j - 1];
            values[j - 1] = t;
        }
}

/* a checksum of a double: its value in millionths, rounded */
static int millionths(double x) {
    return (int)floor(x * 1e6 + 0.5);
}

double a[N * N], b[N * N], c[N * N], d[N * N], e[N * N], s[N * N], spd[N * N];

static int all(int show) {
    int checksum = 0;
    seed = 12345;
    random_matrix(a);
    random_matrix(b);

    add(c, a, b);
    subtract(d, a, b);
    scale(e, a, 2.5);
    if (show) printf("sum %.6f, difference %.6f, scaled %.6f\n", total(c), total(d), total(e));
    checksum += millionths(total(c)) + millionths(total(d));

    transpose(c, a);
    multiply(d, a, b);
    multiply_rows(e, a, b);
    if (show) printf("traces %.6f %.6f, product %.6f, the two ways apart %.3g\n", trace(a), trace(c), total(d), largest_difference(d, e));
    checksum += millionths(total(d)) + millionths(trace(c));

    /* symmetric (A + A^T) and positive definite (A A^T + N I) */
    add(s, a, c);
    multiply(spd, a, c);
    for (int i = 0; i < N; i++) AT(spd, i, i) += N;

    double det = determinant(a);
    int order[N];
    double x[N], bv[N], r[N];
    copy(d, a);
    lu(d, order);
    for (int i = 0; i < N; i++) bv[i] = i + 1.0;
    solve(x, d, order, bv);
    double residual = 0.0, xsum = 0.0;
    for (int i = 0; i < N; i++) {
        double sum = 0.0;
        for (int j = 0; j < N; j++) sum += AT(a, i, j) * x[j];
        r[i] = sum - bv[i];
        if (fabs(r[i]) > residual) residual = fabs(r[i]);
        xsum += x[i];
    }
    if (show) printf("determinant %.6e, x sums to %.6f, A x - b at most %.2e\n", det, xsum, residual);
    checksum += millionths(xsum);

    inverse(e, a);
    multiply(d, a, e);
    if (show) printf("inverse %.6f, A A^-1 off the identity by %.2e\n", total(e), off_identity(d));
    checksum += millionths(total(e));

    double v[N];
    double lambda = power_iteration(spd, v);
    if (show) printf("largest eigenvalue %.6f, its vector %.6f\n", lambda, v[0] + v[N - 1]);
    checksum += millionths(lambda);

    jacobi(d, e, s);
    double values[N];
    for (int i = 0; i < N; i++) values[i] = AT(d, i, i);
    for (int i = 1; i < N; i++)
        for (int j = i; j > 0 && values[j] < values[j - 1]; j--) {
            double t = values[j];
            values[j] = values[j - 1];
            values[j - 1] = t;
        }
    /* V^T V = I, and S V = V D */
    transpose(c, e);
    multiply(b, c, e);
    if (show) printf("eigenvalues %.6f .. %.6f (sum %.6f = trace %.6f), vectors off orthonormal by %.2e\n", values[0], values[N - 1], trace(d), trace(s), off_identity(b));
    checksum += millionths(values[0]) + millionths(values[N - 1]);

    qr(d, e, a);
    multiply(c, d, e);
    double below = 0.0;
    for (int i = 0; i < N; i++)
        for (int j = 0; j < i; j++)
            if (fabs(AT(e, i, j)) > below) below = fabs(AT(e, i, j));
    if (show) printf("QR: R's diagonal %.6f, Q R - A at most %.2e, below R's diagonal %.2e\n", trace(e), largest_difference(c, a), below);
    checksum += millionths(trace(e));

    int ok = cholesky(d, spd);
    transpose(c, d);
    multiply(e, d, c);
    if (show) printf("Cholesky %s: L's diagonal %.6f, L L^T - A at most %.2e\n", ok ? "done" : "failed", trace(d), largest_difference(e, spd));
    checksum += millionths(trace(d));

    /* the last row a sum of the two before it: one fewer independent row */
    copy(c, a);
    for (int j = 0; j < N; j++) AT(c, N - 1, j) = AT(c, N - 2, j) + AT(c, N - 3, j);
    int full = rank(a, 1e-9), less = rank(c, 1e-9);
    if (show) printf("rank %d, and %d with a row made of two others\n", full, less);
    checksum += full * 10 + less;

    svd(values, e, a);
    double product = 1.0;
    for (int i = 0; i < N; i++) product *= values[i];
    if (show) printf("singular values %.6f .. %.6f, their product %.6e (|determinant| %.6e)\n", values[0], values[N - 1], product, fabs(det));
    checksum += millionths(values[0]) + millionths(values[N - 1]);
    return checksum;
}

int main(void) {
    int checksum = 0;
    for (int round = 0; round < ROUNDS; round++) checksum = all(round == ROUNDS - 1);
    printf("Checksum %d\n", checksum);
    return 0;
}
