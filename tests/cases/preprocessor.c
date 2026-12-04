#include <stdio.h>

#define WIDTH 20
#define HEIGHT 10
#define AREA (WIDTH * HEIGHT)
#define SQ(x) ((x) * (x))
#define MAX(a, b) ((a) > (b) ? (a) : (b))
#define CLAMP(v, lo, hi) MAX(lo, (v) < (hi) ? (v) : (hi))
#define GREETING "hello"
#define LEVEL 3

#if LEVEL > 2 && defined(WIDTH)
#define MODE "hard"
#elif LEVEL > 1
#define MODE "normal"
#else
#define MODE "easy"
#endif

#ifndef SPEED
#define SPEED 4
#endif

/* the C compiler is the reference, whatever system it says it is */
#define SYSTEM "known"

typedef struct { int x, y; } Point;

int main(void) {
    printf("%d %d %d %d %d %d\n", WIDTH, HEIGHT, AREA, SQ(3 + 1), MAX(4, 9), MAX(10, 2));
    printf("%d %d %d\n", CLAMP(15, 0, 10), CLAMP(-5, 0, 10), CLAMP(7, 0, 10));
    printf("%s %s %d %s\n", GREETING, MODE, SPEED, SYSTEM);
#undef WIDTH
#define WIDTH 99
    printf("%d %d %s\n", WIDTH, 1 + 2 + 3, "ok");
    printf("%d %d %d %d\n", (2 + 3) * (2 + 3), 0, 5, 1 + 2 + 3 + 4);
    Point p = {3, SQ(2)};
    printf("Point { x: %d, y: %d }\n", p.x, p.y);
    return 0;
}
