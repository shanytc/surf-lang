#include <stdio.h>
#include <math.h>
#define MANY 5
#define STEPS 5000000
#define PI 3.141592653589793

typedef struct { double x, y, z, vx, vy, vz, mass; } Body;

static double energy(const Body *b) {
    double e = 0;
    for (int i = 0; i < MANY; i++) {
        e += 0.5 * b[i].mass * (b[i].vx * b[i].vx + b[i].vy * b[i].vy + b[i].vz * b[i].vz);
        for (int j = i + 1; j < MANY; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            e -= b[i].mass * b[j].mass / sqrt(dx * dx + dy * dy + dz * dz);
        }
    }
    return e;
}

static void advance(Body *b, double dt) {
    for (int i = 0; i < MANY; i++)
        for (int j = i + 1; j < MANY; j++) {
            double dx = b[i].x - b[j].x, dy = b[i].y - b[j].y, dz = b[i].z - b[j].z;
            double d2 = dx * dx + dy * dy + dz * dz;
            double mag = dt / (d2 * sqrt(d2));
            double mi = b[i].mass * mag, mj = b[j].mass * mag;
            b[i].vx -= dx * mj;
            b[i].vy -= dy * mj;
            b[i].vz -= dz * mj;
            b[j].vx += dx * mi;
            b[j].vy += dy * mi;
            b[j].vz += dz * mi;
        }
    for (int i = 0; i < MANY; i++) {
        b[i].x += dt * b[i].vx;
        b[i].y += dt * b[i].vy;
        b[i].z += dt * b[i].vz;
    }
}

int main(void) {
    Body b[MANY] = {
        {0.0, 0.0, 0.0, 0.0 * 365.24, 0.0 * 365.24, 0.0 * 365.24, 1.0 * 4.0 * PI * PI},
        {4.841431442464721, -1.1603200440274284, -0.10362204447112311, 0.001660076642744037 * 365.24, 0.007699011184197404 * 365.24, -0.0000690460016972063023 * 365.24, 0.0009547919384243266 * 4.0 * PI * PI},
        {8.34336671824458, 4.124798564124305, -0.4035234171143214, -0.002767425107264118 * 365.24, 0.004998528012349172 * 365.24, 0.0000230417297573763929 * 365.24, 0.0002858859806661308 * 4.0 * PI * PI},
        {12.894369562139131, -15.111151401698631, -0.22330757889265573, 0.002964601375647616 * 365.24, 0.0023784717395948095 * 365.24, -0.0000296589568540237556 * 365.24, 0.0000436624404335156298 * 4.0 * PI * PI},
        {15.379697114850917, -25.919314609987964, 0.17925877295037118, 0.0026806777249038932 * 365.24, 0.001628241700382423 * 365.24, -0.0000951592254519715870 * 365.24, 0.0000515138902046611451 * 4.0 * PI * PI},
    };
    double px = 0, py = 0, pz = 0, sum = 0;
    for (int i = 0; i < MANY; i++) {
        px += b[i].vx * b[i].mass;
        py += b[i].vy * b[i].mass;
        pz += b[i].vz * b[i].mass;
    }
    b[0].vx = -px / b[0].mass;
    b[0].vy = -py / b[0].mass;
    b[0].vz = -pz / b[0].mass;
    printf("%.9f\n", energy(b));
    for (int step = 0; step < STEPS; step++) {
#if VARIANT
        advance(b, 0.02);
        if (step % 100 == 0) sum += energy(b);
#else
        advance(b, 0.01);
#endif
    }
    printf("%.9f %.9f\n", energy(b), sum);
    return 0;
}
