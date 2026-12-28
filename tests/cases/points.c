// The C twin of points.sf.
#include <math.h>
#include <stdio.h>

typedef struct { double x; double y; double z; double vx; double vy; double vz; double mass; } Body;
typedef struct { double x; double y; double z; double mass; } Place;
typedef struct { double x; double y; double z; } Speed;
typedef struct { double mass; int id; double x; double y; double z; double vx; double vy; double vz; } Tagged;

void show(Body *b, int n) {
    for (int i = 0; i < n; i++) { printf("%.17g %.17g %.17g %.17g %.17g %.17g\n", b[i].x, b[i].y, b[i].z, b[i].vx, b[i].vy, b[i].vz); }
}

// ten pairs: two fours of roots and two left; the points looked at, and one pushed, every few steps
double five(int steps) {
    Body b[5] = {
        { 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 39.5 },
        { 4.84, -1.16, -0.103, 0.606, 2.81, -0.025, 0.0377 },
        { 8.34, 4.12, -0.403, -1.01, 1.82, 0.0084, 0.0112 },
        { 12.89, -15.11, -0.223, 1.08, 0.868, -0.0108, 0.0017 },
        { 15.37, -25.9, 0.179, 0.979, 0.594, -0.0347, 0.002 },
    };
    double seen = 0.0;
    for (int step = 0; step < steps; step++) {
        for (int i = 0; i < 5; i++) {
            for (int j = i + 1; j < 5; j++) {
                double dx = b[i].x - b[j].x;
                double dy = b[i].y - b[j].y;
                double dz = b[i].z - b[j].z;
                double d2 = dx * dx + dy * dy + dz * dz;
                double mag = 0.01 / (d2 * sqrt(d2));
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
            b[i].x += 0.01 * b[i].vx;
            b[i].y += 0.01 * b[i].vy;
            b[i].z += 0.01 * b[i].vz;
        }
        if (step % 7 == 3) {
            seen += b[1].x * b[2].vz;
            b[3].vy += 0.125;
            b[4].mass += 0.001;
        }
    }
    show(b, 5);
    return seen;
}

// roots and nothing divided by them, and a place that stays
void springs(int steps, double stiff) {
    Body b[4] = {
        { 1.0, 0.5, -0.25, 0.1, 0.0, 0.3, 1.5 },
        { -1.0, 0.75, 0.5, 0.0, -0.2, 0.1, 0.7 },
        { 0.3, -1.5, 1.25, 0.05, 0.4, 0.0, 2.0 },
        { 0.9, 1.1, 2.0, -0.3, 0.0, -0.1, 1.1 },
    };
    for (int step = 0; step < steps; step++) {
        for (int i = 0; i < 4; i++) {
            for (int j = i + 1; j < 4; j++) {
                double dx = b[i].x - b[j].x;
                double dy = b[i].y - b[j].y;
                double dz = b[i].z - b[j].z;
                double pull = (sqrt(dz * dz + dx * dx + dy * dy) - 1.5) * stiff;
                b[i].vx -= dx * pull;
                b[i].vy -= dy * pull;
                b[i].vz -= dz * pull;
                b[j].vx += pull * dx;
                b[j].vy += pull * dy;
                b[j].vz += pull * dz;
            }
        }
        for (int i = 0; i < 4; i++) {
            b[i].vx -= (b[i].x - 0.5) * 0.003;
            b[i].vy -= (b[i].y - 0.25) * 0.003;
            b[i].vz -= (b[i].z - 1.75) * 0.003;
        }
        for (int i = 0; i < 4; i++) {
            b[i].x += 0.02 * b[i].vx;
            b[i].y += 0.02 * b[i].vy;
            b[i].z += 0.02 * b[i].vz;
        }
    }
    show(b, 4);
}

// where they are and how fast in two arrays, a different number above each root, and three pairs
void apart(int steps, double softer) {
    Place p[3] = {
        { 1.0, 2.0, 3.0, 5.0 },
        { -2.0, 0.5, 1.0, 0.25 },
        { 0.0, -3.0, 2.5, 1.75 },
    };
    Speed v[3] = {{ 0.0, 0.1, 0.0 }, { 0.5, 0.0, -0.5 }, { -0.25, 0.25, 0.0 }};
    for (int step = 0; step < steps; step++) {
        for (int i = 0; i < 3; i++) {
            for (int j = i + 1; j < 3; j++) {
                double dx = p[i].x - p[j].x;
                double dy = p[i].y - p[j].y;
                double dz = p[i].z - p[j].z;
                double d2 = dx * dx + dy * dy + dz * dz + softer;
                double force = 0.7 * p[i].mass * p[j].mass / (d2 * sqrt(d2)) * 0.01;
                v[i].x -= dx * (force * 0.2);
                v[i].y -= dy * (force * 0.2);
                v[i].z -= dz * (force * 0.2);
                v[j].x += dx * force;
                v[j].y += dy * force;
                v[j].z += dz * force;
            }
        }
        for (int i = 0; i < 3; i++) {
            p[i].x += 0.01 * v[i].x;
            p[i].y += 0.01 * v[i].y;
            p[i].z += 0.01 * v[i].z;
        }
    }
    for (int i = 0; i < 3; i++) { printf("%.17g %.17g %.17g %.17g %.17g %.17g\n", p[i].x, p[i].y, p[i].z, v[i].x, v[i].y, v[i].z); }
}

// two steps in each round: the second's roots wait for the first's
void twice(int steps) {
    Tagged b[3] = {
        { 2.0, 1, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1 },
        { 0.5, 2, 3.0, 1.0, -1.0, 0.0, 0.7, 0.0 },
        { 0.25, 3, -2.0, 4.0, 0.5, 0.4, 0.0, 0.0 },
    };
    for (int step = 0; step < steps; step++) {
        for (int half = 0; half < 2; half++) {
            for (int i = 0; i < 3; i++) {
                for (int j = i + 1; j < 3; j++) {
                    double dx = b[i].x - b[j].x;
                    double dy = b[i].y - b[j].y;
                    double dz = b[i].z - b[j].z;
                    double inv = 1.0 / sqrt(dx * dx + dy * dy + dz * dz);
                    double mag = inv * inv * inv * 0.005;
                    b[i].vx -= dx * (b[j].mass * mag);
                    b[i].vy -= dy * (b[j].mass * mag);
                    b[i].vz -= dz * (b[j].mass * mag);
                    b[j].vx += dx * (b[i].mass * mag);
                    b[j].vy += dy * (b[i].mass * mag);
                    b[j].vz += dz * (b[i].mass * mag);
                }
            }
            for (int i = 0; i < 3; i++) {
                b[i].x += 0.005 * b[i].vx;
                b[i].y += 0.005 * b[i].vy;
                b[i].z += 0.005 * b[i].vz;
            }
        }
    }
    for (int i = 0; i < 3; i++) { printf("%d %.17g %.17g %.17g %.17g %.17g %.17g\n", b[i].id, b[i].x, b[i].y, b[i].z, b[i].vx, b[i].vy, b[i].vz); }
}

// numbers so great and so small that squares are infinite, or nothing; a number kept in a register all through
double far(int steps, double kept) {
    Body b[3] = {
        { 1e160, -1e160, 0.5, 0.0, 1e150, -0.0, 1.0 },
        { 2.0, 3.0, -4.0, 1.0, -1.0, 5e-324, 1e-300 },
        { 2.0, 3.0, 4.0, -1.0, 1e-310, 0.25, 1e300 },
    };
    for (int step = 0; step < steps; step++) {
        for (int i = 0; i < 3; i++) {
            for (int j = i + 1; j < 3; j++) {
                double dx = b[i].x - b[j].x;
                double dy = b[i].y - b[j].y;
                double dz = b[i].z - b[j].z;
                double d2 = dx * dx + dy * dy + dz * dz;
                double mag = 0.5 / (d2 * sqrt(d2));
                b[i].vx -= dx * (b[j].mass * mag);
                b[i].vy -= dy * (b[j].mass * mag);
                b[i].vz -= dz * (b[j].mass * mag);
                b[j].vx += dx * (b[i].mass * mag);
                b[j].vy += dy * (b[i].mass * mag);
                b[j].vz += dz * (b[i].mass * mag);
            }
        }
        for (int i = 0; i < 3; i++) {
            b[i].x += 0.5 * b[i].vx;
            b[i].y += 0.5 * b[i].vy;
            b[i].z += 0.5 * b[i].vz;
        }
    }
    show(b, 3);
    return kept * 2.0;
}

int main(void) {
    printf("%.17g\n", five(1000));
    printf("%.17g\n", five(0));
    springs(400, 0.004);
    apart(300, 0.01);
    twice(250);
    printf("%.17g\n", far(3, 1.25));
    return 0;
}
