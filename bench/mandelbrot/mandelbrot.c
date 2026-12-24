#include <stdio.h>
#include <stdint.h>
#define W 1200
#define H 800
#if VARIANT
#define LEFT -0.7463
#define TOP 0.1102
#define STEP 0.0000025
#define MOST 1000
#else
#define LEFT -2.0
#define TOP -1.0
#define STEP 0.0025
#define MOST 300
#endif

static int steps(double cx, double cy) {
    double x = 0, y = 0;
    for (int i = 0; i < MOST; i++) {
        double xx = x * x, yy = y * y;
        if (xx + yy > 4.0) return i;
        y = 2.0 * x * y + cy;
        x = xx - yy + cx;
    }
    return MOST;
}

int main(void) {
    uint64_t total = 0;
    int inside = 0;
    for (int row = 0; row < H; row++)
        for (int col = 0; col < W; col++) {
            int n = steps(LEFT + col * STEP, TOP + row * STEP);
            total += (uint64_t)n;
            if (n == MOST) inside++;
        }
    printf("%llu %d\n", (unsigned long long)total, inside);
    return 0;
}
