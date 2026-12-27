// Loops with a root in each round (see `twos`): any count of rounds, written in the program or not, and rounds
// that write what another reads.
#include <stdio.h>
#include <math.h>

typedef struct { double x, y, vx, vy, mass; } Body;

static void pulls(Body *b, int n, double dt) {
    for (int i = 0; i < n; i++) {
        for (int j = i + 1; j < n; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            double d2 = dx * dx + dy * dy + 0.01;
            double mag = dt / (d2 * sqrt(d2));
            b[i].vx -= dx * b[j].mass * mag;
            b[i].vy -= dy * b[j].mass * mag;
            b[j].vx += dx * b[i].mass * mag;
            b[j].vy += dy * b[i].mass * mag;
        }
    }
    for (int i = 0; i < n; i++) {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
    }
}

static double five(Body *b) {
    double e = 0.0;
    for (int i = 0; i < 5; i++) {
        for (int j = i + 1; j < 5; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy + 0.01);
        }
    }
    return e;
}

// each round reads what the one before it wrote
static void chain(double *a, int n) {
    for (int j = 1; j < n; j++) {
        a[j] = sqrt(a[j - 1] + a[j] * 3.0) / (a[j - 1] + 1.0);
    }
}

// each writes what the next reads
static void forward(double *a, int n) {
    int j = 0;
    while (j < n - 1) {
        a[j + 1] += sqrt(a[j]) / 7.0;
        j += 1;
    }
}

// one place written by all the rounds
static void same(double *a, int k, int n) {
    for (int j = 0; j < n; j++) {
        a[k] = a[k] / 2.0 + sqrt(a[j] + 2.0);
    }
}

static double total(double *a, int n) {
    double t = 0.0;
    for (int j = 0; j < n; j++) {
        t += sqrt(a[j]) / (a[j] + 0.5);
    }
    return t;
}

int main(void) {
    Body b[9];
    for (int n = 0; n < 10; n++) {
        for (int i = 0; i < 9; i++) {
            b[i].x = i * 1.5 - 3.0;
            b[i].y = (i * i % 7) * 0.75;
            b[i].vx = 0.0;
            b[i].vy = i * 0.125;
            b[i].mass = 1.0 + i * 0.5;
        }
        for (int step = 0; step < 20; step++) { pulls(b, n, 0.01); }
        printf("%d %.12f %.12f %.12f\n", n, b[0].x + b[1].vy, b[n / 2].vx, five(b));
    }
    double a[12];
    for (int n = 0; n < 13; n++) {
        for (int i = 0; i < 12; i++) { a[i] = i * 1.25 + 0.5; }
        chain(a, n);
        printf("%.12f ", total(a, n));
        forward(a, n);
        printf("%.12f ", total(a, n));
        for (int k = 0; k < 3; k++) { same(a, k, n); }
        printf("%.12f\n", total(a, 12));
    }
    int least = -2147483647 - 1;
    printf("%.1f %.1f\n", total(a, least), total(a, -1));
    pulls(b, least, 1.0);
}
