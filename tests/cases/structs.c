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

typedef struct { int x, y; } Point;
typedef struct { int w, h; } Size;
typedef struct { unsigned char r, g, b; float alpha; } Pixel;
typedef struct Cell { int value; struct Cell *next; } Cell;
typedef struct { Point a, b; } Line;
typedef struct { int a, b, c; } Triple;
typedef struct { unsigned char a; int b; unsigned char c; } Packed;
typedef struct { const char *name; int initial; int age; double height; } Person;
typedef struct { int count, step; } Counter;
typedef struct { double x, y; } Vec2;
typedef struct { double celsius; } Temperature;

static Point P(int x, int y) { Point p = {x, y}; return p; }
static void show(Point p) { printf("Point { x: %d, y: %d }", p.x, p.y); }
static void showln(Point p) { show(p); printf("\n"); }
static void show_size(Size s) { printf("Size { w: %d, h: %d }", s.w, s.h); }
static void show_line(Line l) { printf("Line { a: "); show(l.a); printf(", b: "); show(l.b); printf(" }"); }
static int eq(Point a, Point b) { return a.x == b.x && a.y == b.y; }
static int person_eq(Person a, Person b) {
    return a.name == b.name && a.initial == b.initial && a.age == b.age && a.height == b.height;
}

static int len2(Point p) { return p.x * p.x + p.y * p.y; }
static void move_by(Point *p, int dx, int dy) { p->x += dx; p->y += dy; }
static Point swapped(Point p) { return P(p.y, p.x); }
static Point plus(Point a, Point b) { return P(a.x + b.x, a.y + b.y); }
static int length2(Line l) { int dx = l.b.x - l.a.x, dy = l.b.y - l.a.y; return dx * dx + dy * dy; }
static Point moved(Point p) { p.x += 100; move_by(&p, 0, 100); return p; }
static void grow(Size *s, int by) { s->w += by; s->h += by; }
static void reset(Size *s) { Size one = {1, 1}; *s = one; }
static Point mid(Line l) { return P((l.a.x + l.b.x) / 2, (l.a.y + l.b.y) / 2); }
static Point walk(Point p, int n) { return n == 0 ? p : walk(plus(p, P(1, 2)), n - 1); }
static void show_counter(Counter c) { printf("Counter { count: %d, step: %d }", c.count, c.step); }

int main(void) {
    Point a = {1, 2}, b = {3, 4}, c = {5, 6}, d = {7, 8}, e = {9, 10}, f = {11, 12}, g = {13, 14}, h = {0, 0}, i = {15, 16}, j = {0, 18};
    show(a); show(b); printf("\n");
    show(c); printf(" "); show(d); printf(" "); show(e); printf(" "); show(f); printf("\n");
    show(g); printf(" "); show(h); printf(" "); show(i); printf(" "); show(j); printf("\n");

    a.x = 100; a.y += 5; a.x--;
    printf("%d %d %d\n", a.x, a.y, a.x * a.y);
    int *px = &a.x; *px = 7;
    showln(a);

    Point copy = a; copy.x = 0;
    show(a); showln(copy);
    Point back = moved(a);
    show(a); showln(back);
    show(swapped(a)); show(plus(a, b)); printf("%d\n", len2(a));
    move_by(&a, 1, 1);
    showln(a);
    showln(walk(P(0, 0), 5));
    Point z = {30, 31};
    show(P(31, 31)); showln(z);
    z = P(20, 22);
    showln(z);
    printf("%s%s%s%s\n", truth(eq(a, P(8, 8))), truth(eq(a, b)), truth(!eq(a, b)), truth(eq(P(1, 2), P(1, 2))));

    Size s = {2, 3};
    grow(&s, 10);
    show_size(s); printf("%d\n", s.w * s.h);
    reset(&s);
    show_size(s); printf("\n");
    Pixel px2 = {255, 128, 0, 0.5f};
    printf("Pixel { r: %d, g: %d, b: %d, alpha: %s }\n", px2.r, px2.g, px2.b, RS(px2.alpha));
    printf("%d%s\n", px2.r + px2.g, RS(px2.alpha * 2));

    Line line = {{0, 0}, {3, 4}};
    show_line(line); printf("\n");
    printf("%d", length2(line)); show(mid(line)); printf("%d\n", line.b.x);
    line.a.x = 1; line.b = P(9, 9);
    show_line(line); printf("\n");
    Point *pa = &line.a; pa->y = 5;
    showln(line.a);

    Cell first = {1, 0}, second = {2, &first}, third = {3, &second};
    int sum = 0;
    for (Cell *at = &third; at; at = at->next) sum += at->value;
    printf("sum %d via %d\n", sum, third.next->next->value);

    Point *points = malloc(sizeof(Point) * 4);
    for (int k = 0; k < 4; k++) points[k] = P(k, k * k);
    points[2].x = 20;
    (points + 3)->y = 30;
    Point *last = &points[3];
    show(points[0]); show(points[1]); show(points[2]); showln(*last);
    printf("%d%d%d%d\n", (int)(last - points), (int)sizeof(Point), (int)sizeof(Line), (int)sizeof(Size));

    Person ann = {"Ann", 'A', 30, 1.75};
    printf("Person { name: \"%s\", initial: '%c', age: %d, height: %s }\n", ann.name, ann.initial, ann.age, R(ann.height));
    printf("\"%s\" is %d\n", ann.name, ann.age);
    Person older = ann; older.age += 1;
    printf("%d%d%s\n", older.age, ann.age, truth(person_eq(older, ann)));

    Counter counter = {0, 3};
    counter.count += counter.step; counter.count += counter.step;
    Counter zero = {0, 0};
    show_counter(counter); show_counter(zero); printf("\n");
    Vec2 v = {1.5, 2.0};
    printf("Vec2 { x: %s, y: %s }%s\n", R(v.x), R(v.y), R(v.x * 2.0 + v.y * 4.0));
    printf("%.2f %8.3f| Vec2 { x: %s, y: %s }\n", v.x, v.y, R(v.x), R(v.y));
    Temperature t = {(212.0 - 32.0) * 5.0 / 9.0};
    printf("%s\n", R(t.celsius));

    Triple neg = {-1, -100000, -2147483647 - 1};
    Triple neg2 = neg;
    Triple *triples = malloc(sizeof(Triple) * 5);
    triples[4] = neg2;
    Triple *far = &triples[4];
    printf("Triple { a: %d, b: %d, c: %d }%d%d%d%d\n", triples[4].a, triples[4].b, triples[4].c, (int)(far - triples),
           (int)((triples + 3) - (far - 2)), (int)sizeof(Triple), (int)sizeof(Pixel));

    printf("%d\n", (int)sizeof(Packed));
    showln(P(1, 2));
    z = P(0, 5);
    show(z); printf("1\n");

    for (int k = 0; k < 3; k++) {
        Point p = {0, 0};
        p.x += k;
        showln(p);
    }
    showln(3 > 2 ? a : b);
    return 0;
}
