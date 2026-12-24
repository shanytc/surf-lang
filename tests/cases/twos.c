// Roots and divisions two at a time (see lir/twos.rs): the same numbers to the last digit.
#include <math.h>
#include <stdio.h>
typedef struct { double x, y, z, vx, vy, vz, mass; } Body;

void advance(Body *b, double dt) {
    for (int i = 0; i < 5; i++) {
        for (int j = i + 1; j < 5; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            double dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            double mi = b[i].mass * mag;
            double mj = b[j].mass * mag;
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    }
    for (int i = 0; i < 5; i++) {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}

void three(Body *b, double dt) {
    for (int i = 0; i < 3; i++) {
        for (int j = i + 1; j < 3; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            double dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            double mi = b[i].mass * mag;
            double mj = b[j].mass * mag;
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    }
    for (int i = 0; i < 3; i++) {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}

double energy(Body *b) {
    double e = 0.0;
    for (int i = 0; i < 4; i++) {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy);
        for (int j = i + 1; j < 4; j++) {
            double dx = b[i].x - b[j].x;
            double dy = b[i].y - b[j].y;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy);
            b[j].mass *= 1.0001;
        }
    }
    return e;
}

double lengths(Body *b) {
    double last = 1.0;
    for (int i = 0; i < 2; i++) {
        for (int j = 0; j < 4; j++) {
            double r = sqrt(b[j].x * b[j].x + b[j].y * b[j].y + 1.0);
            double q = sqrt(last * last + b[j].z * b[j].z);
            b[j].x = b[j].x / r;
            b[j].y = b[j].y / r;
            b[j].z = r - q;
            last = q / (1.0 + r);
        }
    }
    return last;
}

void show(Body *b) {
    for (int i = 0; i < 5; i++) {
        printf("%.17g %.17g %.17g %.17g %.17g %.17g %.17g\n", b[i].x, b[i].y, b[i].z, b[i].vx, b[i].vy, b[i].vz, b[i].mass);
    }
}

int main(void) {
    Body b[5] = {
        { 0.0, 0.0, 0.0, 0.01, 0.02, -0.01, 39.5 },
        { 4.84, -1.16, -0.103, 0.6, 2.8, -0.02, 0.0377 },
        { 8.34, 4.12, -0.4, -1.01, 1.82, 0.008, 0.0113 },
        { 12.89, -15.11, -0.22, 1.08, 0.87, -0.01, 0.0017 },
        { 15.4, -25.9, 0.18, 0.98, 0.59, -0.034, 0.002 },
    };
    double total = 0.0;
    for (int k = 0; k < 50; k++) {
        advance(b, 0.01);
        total += energy(b);
    }
    show(b);
    for (int k = 0; k < 20; k++) {
        three(b, 0.02);
    }
    show(b);
    printf("%.17g %.17g\n", total, lengths(b));
    show(b);
    return 0;
}
