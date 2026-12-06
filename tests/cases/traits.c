#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

/* A float as Python shows it (Surf's `{}`): the shortest digits that read back as the same
   number (the same float if `single`), plain for exponents -4 to 15, else 1.5e+16; whole numbers
   end in `.0`. */
static const char *repr(double x, int single) {
    static char outs[16][64];
    static int next;
    char *out = outs[next++ % 16];
    char work[64];
    if (x != x) return "nan";
    if (x - x != 0) return x < 0 ? "-inf" : "inf";
    int p = 0;
    for (; p < 16; p++) {
        snprintf(work, sizeof work, "%.*e", p, x);
        double back = strtod(work, 0);
        if (single ? (float)back == (float)x : back == x) break;
    }
    snprintf(work, sizeof work, "%.*e", p, x);
    int start = work[0] == '-' ? 1 : 0, digits = 0, at = start;
    while (work[at] != 'e' && work[at] != 'E') {
        if (work[at] != '.') work[start + digits++] = work[at];
        at++;
    }
    int power = atoi(work + at + 1), o = 0;
    if (start) out[o++] = '-';
    if (-4 <= power && power < 16) {
        if (power < 0) {
            out[o++] = '0';
            out[o++] = '.';
            for (int z = 0; z < -power - 1; z++) out[o++] = '0';
            for (int d = 0; d < digits; d++) out[o++] = work[start + d];
        } else {
            for (int d = 0; d < power + 1; d++) out[o++] = d < digits ? work[start + d] : '0';
            out[o++] = '.';
            if (digits > power + 1) {
                for (int d = power + 1; d < digits; d++) out[o++] = work[start + d];
            } else {
                out[o++] = '0';
            }
        }
        out[o] = 0;
        return out;
    }
    out[o++] = work[start];
    if (digits > 1) {
        out[o++] = '.';
        for (int d = 1; d < digits; d++) out[o++] = work[start + d];
    }
    out[o++] = 'e';
    if (power < 0) {
        out[o] = '-';
        power = -power;
    } else {
        out[o] = '+';
    }
    o++;
    sprintf(out + o, "%02d", power);
    return out;
}
#define R(x) repr((x), 0)
#define RS(x) repr((x), 1)

static const char *truth(int value) { return value ? "true" : "false"; }

/* A trait view in C: where the struct is, and which struct it is. */
enum { CIRCLE = 1, SQUARE, CUBE };
typedef struct { void *data; int id; } View;
typedef struct { double r; const char *label; } Circle;
typedef struct { double side; const char *label; } Square;
typedef struct { double edge; } Cube;
typedef struct { int left, right; } Pair;
typedef struct { int n; } Ticker;
typedef struct { View main; int count; } Scene;

static View view(void *data, int id) { View v = {data, id}; return v; }

static double area(View s) {
    switch (s.id) {
    case CIRCLE: { Circle *c = s.data; return 3.0 * c->r * c->r; }
    case SQUARE: { Square *q = s.data; return q->side * q->side; }
    default: { Cube *k = s.data; return 6.0 * k->edge * k->edge; }
    }
}
static const char *name(View s) { return s.id == CIRCLE ? "circle" : s.id == SQUARE ? "square" : "cube"; }
static void scale(View s, double k) {
    switch (s.id) {
    case CIRCLE: ((Circle *)s.data)->r *= k; break;
    case SQUARE: ((Square *)s.data)->side *= k; break;
    default: ((Cube *)s.data)->edge *= k;
    }
}
static void describe(View s) {
    if (s.id == SQUARE) printf("a square of side %s\n", R(((Square *)s.data)->side));
    else printf("%s of area %.2f\n", name(s), area(s));
}
static void show(View s) {
    switch (s.id) {
    case CIRCLE: { Circle *c = s.data; printf("Circle { r: %s, label: \"%s\" }", R(c->r), c->label); break; }
    case SQUARE: { Square *q = s.data; printf("Square { side: %s, label: \"%s\" }", R(q->side), q->label); break; }
    case CUBE: { Cube *k = s.data; printf("Cube { edge: %s }", R(k->edge)); break; }
    default: printf("null");
    }
}
static double total_area(View *shapes, int n) {
    double sum = 0.0;
    for (int i = 0; i < n; i++) sum += area(shapes[i]);
    return sum;
}
static const char *biggest(View a, View b) { return area(a) >= area(b) ? name(a) : name(b); }

int main(void) {
    Circle c = {1.0, "c"};
    Square sq = {2.0, "sq"};
    Cube cube = {1.0};

    View s = view(&c, CIRCLE);
    printf("%s%s\n", R(area(s)), name(s));
    c.r = 2.0;
    printf("%s\n", R(area(s)));
    scale(s, 0.5);
    printf("%s\n", R(c.r));
    describe(s);
    describe(view(&c, CIRCLE));
    s = view(&sq, SQUARE);
    describe(s);
    s = view(&cube, CUBE);
    describe(s);
    show(s); printf("\n");

    View *shapes = malloc(sizeof(View) * 3);
    shapes[0] = view(&c, CIRCLE);
    shapes[1] = view(&sq, SQUARE);
    shapes[2] = view(&cube, CUBE);
    printf("%s\n", R(total_area(shapes, 3)));
    for (int i = 0; i < 3; i++) scale(shapes[i], 2.0);
    printf("%s%s%s\n", R(c.r), R(sq.side), R(cube.edge));
    printf("%s\n", R(total_area(shapes, 3)));
    for (int i = 0; i < 3; i++) { show(shapes[i]); printf("\n"); }

    printf("label %s\n", sq.label);
    sq.label = "renamed";
    printf("%s%s\n", sq.label, sq.label);

    printf("%s%s\n", R(cube.edge * cube.edge * 2.0), "cube");
    printf("%s\n", R(area(view(&cube, CUBE))));

    printf("%s%s\n", biggest(view(&c, CIRCLE), view(&sq, SQUARE)), biggest(view(&cube, CUBE), view(&c, CIRCLE)));

    View s2 = view(&c, CIRCLE), s3 = view(&c, CIRCLE);
    printf("%s%s%s\n", truth(s2.data == s3.data && s2.id == s3.id), truth(s2.data == shapes[1].data && s2.id == shapes[1].id),
           truth(!(s2.data == shapes[0].data && s2.id == shapes[0].id)));

    Circle other = {2.0, "c"};
    View s4 = view(&other, CIRCLE);
    printf("%s%s\n", truth(s2.data == s4.data && s2.id == s4.id), truth(!(s2.data == s4.data && s2.id == s4.id)));
    Scene scene = {view(&sq, SQUARE), 1};
    printf("Scene { main: "); show(scene.main); printf(", count: %d }\n", scene.count);
    scale(scene.main, 0.5);
    printf("%s%s\n", R(sq.side), R(area(scene.main)));
    View empty = {0, 0};
    show(empty); printf("\n");

    Ticker t = {10};
    int first = ++t.n;
    int second = ++t.n;
    printf("%d%d%d\n", first, second, t.n);
    printf("%s\n", R(t.n + 1 + 0.5 + 2 + 0.25 + 3 + 0.125));
    Pair p = {t.n, -t.n};
    printf("Pair { left: %d, right: %d }%d\n", p.left, p.right, -t.n);
    return 0;
}
