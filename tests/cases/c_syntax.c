#include <stdio.h>
#define SIZE 6

static int sum(const int *values, int n) {
    int total = 0;
    for (int i = 0; i < n; i++) total += values[i];
    return total;
}

static const int *largest(const int *values, int n) {
    const int *best = values;
    for (int i = 1; i < n; i++)
        if (values[i] > *best) best = values + i;
    return best;
}

static inline int sign(int x) {
    if (x > 0) return 1;
    else if (x < 0) return -1;
    else return 0;
}

static void classify(int x) {
    if (x % 2 == 0) {
        if (x % 3 == 0) printf("six %d\n", x);
        else printf("even %d\n", x);
    } else printf("odd %d\n", x);
}

typedef struct { int x, y; } Pt;
typedef struct { int a, b, c, d; } Quad;
typedef struct { int a, b, c; } Triple;
static const int STEPS[] = {5, -2, 7};
static int base = 40;
static unsigned char marks[4] = {200, 3};

static int fresh(void) {
    int n = 0;
    n = n + 5;
    int a = n * 2, b = a + n;
    return n + a + b;
}

static int blanks(const Pt *other) {
    Pt target = {0, 0};
    target.x = 9;
    Pt blank = {0, 0};
    target = *other;
    return blank.x + blank.y + target.x * 10 + target.y;
}

static Pt moved(Pt from, int by) {
    Pt to = from;
    to.x += by;
    to.y -= by;
    return to;
}

int main(void) {
    int a[SIZE] = {4, -2, 9, 0, 7, 9};
    int *p = a;
    if (p) *p = 5;
    if (a[1] < 0) a[1] = -a[1]; else a[1] = 100;
    printf("%d %d %d%d%d\n", sum(a, SIZE), *largest(a, SIZE), sign(-8), sign(0), sign(3));
    int i = 0, steps = 0;
    while (i < SIZE) i += 2;
    while (i > 0) { i--; steps++; }
    for (int k = 0; k < 4; k++) classify(k + 3);
    if ((a[0] + a[1]) % 2 == 1) { printf("odd sum %d\n", steps); }
    if ((i == 0) && (steps > 3)) {
        printf("done\n");
    }
    Quad q1 = {11, 22, 33, 44};
    Quad q2;
    q2 = q1;
    q1.d = 5;
    Triple t1 = {7, 8, 9};
    Triple t2;
    t2 = t1;
    printf("%d %d %d\n", q2.a + q2.b * 10 + q2.c * 100 + q2.d * 1000, t2.a + t2.b * 10 + t2.c * 100, q1.d);
    printf("%d\n", fresh());
    Pt start = {3, 4};
    printf("%d\n", blanks(&start));
    Pt next = moved(start, 2);
    next = moved(next, STEPS[0]);
    printf("%d %d %d %d\n", next.x, next.y, STEPS[1] + STEPS[2] + base, marks[0] + marks[1] + marks[3]);
    base += STEPS[2];
    printf("%d\n", base);
    return 0;
}
