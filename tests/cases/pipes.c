#include <math.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

static int twice(int n) { return n * 2; }
static int add(int a, int b) { return a + b; }
static int sub(int a, int b) { return a - b; }
static int clamp(int n, int low, int high) { return n < low ? low : (n > high ? high : n); }
static int area(int w, int h) { return w * h; }
static double half(double x) { return x / 2; }
static double mix(double a, double b) { return a * 10.0 + b; }

static int calls = 0;
static int next(void) { calls += 1; return calls * 10; }
static double next_float(void) { calls += 1; return calls * 1.5; }
static unsigned char next_byte(void) { calls += 1; return (unsigned char)(200 + calls); }
static int next_char(void) { calls += 1; return 'a' + calls; }
static const char *word(void) { calls += 1; return "pipes"; }
static int *spot(int *values) { calls += 1; return values + 1; }
static int same(const char *a, const char *b) { return a[0] == b[0] && a[1] == b[1]; }
static int between(int *low, int *high) { return *low + *high + (int)(high - low); }
static int pair_up(unsigned char a, unsigned char b) { return a * 1000 + b; }
static int letters(int a, int b) { return a * 1000 + b; }

typedef struct { int x, y; } Point;
static int sum(const Point *p) { return p->x + p->y; }
static int plus(const Point *p, int n) { return p->x + p->y + n; }
static int norm_method(const Point *p) { (void)p; return -1; }
static Point make(int x, int y) { calls += 1; Point p = {x, y}; return p; }
static int dot(Point a, Point b) { return a.x * b.x + a.y * b.y; }
static int norm(Point p) { return p.x * p.x + p.y * p.y; }
static Point flipped(Point p) { Point q = {p.y, p.x}; return q; }
static void show(int n) { printf("show %d\n", n); }
static void show_two(int a, int b) { printf("show %d %d\n", a, b); }
static int first(int *values) { return values[0]; }
static int length(const char *text) { int n = 0; while (text[n] != 0) n += 1; return n; }
static int total(int values[3]) { return values[0] + values[1] + values[2]; }

static int python_style(int n) {
    int result = add(twice(n), 1);
    return result * result;
}

int main(void) {
    int x = 5;

    printf("%d %d %d %d %d\n", twice(x), twice(x), add(x, 1), sub(x, 1), sub(1, x));
    printf("%d %d %d %d\n", twice(add(twice(x), 3)), clamp(x, 0, 3), clamp(7, x, 9), clamp(1, 2, x));
    printf("%d %.1f %.1f\n", area(3, 4), mix(half(2.5), 1.0), mix(1.0, 2.5));

    printf("%d %d %d\n", twice(x + 1), twice(1 << 2), twice(add(x * 2 - 1, 1)));
    printf("%d %d %d %.1f\n", twice(x) + 1, add(x, 1) * 2, add(twice(x) * 2, 1), (double)x / 2);
    int ok = twice(x) == 10 && add(x, 1) > 5;
    int low = twice(x) < 10 || sub(x, 9) > 0;
    printf("%s %s %s %d %d\n", truth(ok), truth(low), truth(0 < twice(x) && twice(x) <= 10), twice(x) + 1, twice(x) & 6);

    int a[3] = {10, 20, 30};
    printf("%d %d %d %d %d %d\n", x * 2 + 1, x * x, (x + 1) * (x + 1) - (x + 1), a[1], x > 3 ? x : 0, -x);
    printf("%d %d\n", add(twice(x), x), add(twice(x + 1), twice(x)));

    int once = next();
    once = once * once;
    printf("%d %d\n", once, calls);
    once = next();
    once = add(once, once);
    printf("%d %d\n", once, calls);
    once = sub(100, next());
    printf("%d %d\n", once, calls);
    once = twice(next());
    once = once + once + once;
    printf("%d %d\n", once, calls);
    double mixed = next_float();
    mixed = mix(mixed, mixed);
    printf("%.2f %d\n", mixed, calls);
    mixed = next_float();
    mixed = mixed * mixed + 0.25;
    printf("%.2f %d\n", mixed, calls);
    unsigned char byte = next_byte();
    printf("%d %d\n", pair_up(byte, byte), calls);
    int letter = next_char();
    printf("%d %d\n", letters(letter, letter), calls);
    const char *text = word();
    printf("%d %d\n", same(text, text), calls);
    int *at = spot(a);
    printf("%d %d\n", between(at, at + 1), calls);
    Point made = make(3, 4);
    printf("%d %d\n", dot(made, made), calls);
    made = flipped(make(1, 2));
    printf("%d %d\n", dot(made, made), calls);
    once = next();
    printf("%d %d\n", once > 100 ? once : once + 1, calls);

    int rounds = 0;
    for (;;) {
        int value = next();
        if (!(value > 0 && value < 170)) break;
        rounds += 1;
    }
    printf("%d %d\n", rounds, calls);
    int reached = 0;
    if (x > 9) {
        int value = next();
        reached = value * value > 0;
    }
    printf("%s %d\n", truth(reached), calls);
    int taken = 0;
    if (x < 9) {
        int value = next();
        taken = value * value > 0;
    }
    printf("%s %d\n", truth(taken), calls);
    for (int i = 0; i < 3; i++) {
        int doubled = twice(i);
        printf("%d\n", doubled + doubled * i);
    }

    Point p = {3, 4};
    printf("%d %d %d %d %d %d\n", sum(&p), p.x, plus(&p, 1), plus(&p, 10), norm(p), flipped(p).x);
    Point q = make(5, 6);
    Point r = make(5, 6);
    printf("%d %.1f %d %d\n", abs(-7), sqrt(16.0), q.y, twice(sum(&r)));

    printf("%.1f %.1f %d %d %d %c %d %.1f\n", (double)x, (double)x, (int)7.9, twice((int)7.9), (unsigned char)300, 65, 'b', (double)9);

    printf("%d %d %d %d %d %d\n", twice(x), add(twice(x), 1), twice(5), twice(x + 1), clamp(x, 0, 3), area(3, 4));
    printf("%.2f %.1f %d %d %d %d\n", half(2.5), mix(half(2.5), 1.0), first(a), length("surf"), total(a), first(&a[1]));
    Point s = make(2, 3);
    Point f = flipped(p);
    printf("%d %d %d %d %d %d\n", norm_method(&p), norm(p), flipped(p).x, dot(p, p), sum(&f), norm_method(&s));
    show(x);
    show(twice(x));

    show(x);
    show(x);
    show_two(twice(x), 1);
    once = next();
    show_two(once, once);
    printf("%d\n", twice(x));
    printf("%d\n", x);
    printf("%d items\n", x);
    printf("%d of %d\n", x, 3);
    printf("%d of %d\n", 3, x);
    printf("%d%d%d\n", x, 1, 2);
    printf("over lines: %d\n", add(twice(x), 1));
    printf("%d %d\n", python_style(2), calls);
    return 0;
}
