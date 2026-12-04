#include <stdio.h>
#include <stdlib.h>

/* classes as a tag and the fields of every class in the hierarchy */
enum { ANIMAL, DOG, PUPPY, BIRD };
typedef struct { int kind; const char *name; int legs; int tricks; } Animal;

static const char *speak(const Animal *a) {
    switch (a->kind) {
    case DOG: return "woof";
    case PUPPY: return "yip";
    case BIRD: return "tweet";
    default: return "...";
    }
}
static void describe(const Animal *a) {
    if (a->kind == PUPPY) printf("a puppy:\n");
    printf("%s has %d legs and says %s\n", a->name, a->legs, speak(a));
}
static void show_animal(const Animal *a) {
    if (a->kind == ANIMAL || a->kind == BIRD)
        printf("%s { name: \"%s\", legs: %d }", a->kind == BIRD ? "Bird" : "Animal", a->name, a->legs);
    else
        printf("%s { name: \"%s\", legs: %d, tricks: %d }", a->kind == DOG ? "Dog" : "Puppy", a->name, a->legs, a->tricks);
}

enum { SHAPE, RECT, SQUARE, CIRCLE };
typedef struct { int kind; int id; double w, h, r; } Shape;
static double area(const Shape *s) {
    switch (s->kind) {
    case RECT: case SQUARE: return s->w * s->h;
    case CIRCLE: return 3.0 * s->r * s->r;
    default: return 0;
    }
}
static const char *kind(const Shape *s) {
    switch (s->kind) {
    case RECT: return "rect";
    case SQUARE: return "square";
    case CIRCLE: return "circle";
    default: return "shape";
    }
}
static void destroy(Shape *s) {
    if (s->kind == RECT || s->kind == SQUARE) printf("~Rect %d\n", s->id);
    printf("~Shape %d\n", s->id);
    free(s);
}
static Shape *make(int k, int id, double w, double h, double r) {
    Shape *s = calloc(1, sizeof *s);
    s->kind = k; s->id = id; s->w = w; s->h = h; s->r = r;
    return s;
}

/* whole floats are shown with ".0", as Sulfur shows them */
static void show_float(double x) {
    if (x == (long long)x) printf("%lld.0", (long long)x); else printf("%g", x);
}

int main(void) {
    Animal d = {DOG, "rex", 4, 0}, b = {BIRD, "tweety", 2, 0}, p = {PUPPY, "bit", 4, 0};
    describe(&d);
    describe(&b);
    describe(&p);
    d.tricks += 2;
    show_animal(&d); printf("\n");

    /* a view of d */
    Animal *a = &d;
    a->legs = 3;
    printf("%s %d ", speak(a), d.legs); show_animal(a); printf("\n");
    describe(&b);
    Animal thing = {ANIMAL, "thing", 0, 0};
    describe(&thing);
    printf("%s %s\n", speak(&p), speak(&b));

    printf("%s\n", speak(&b));
    printf("%s %s\n", speak(&p), p.name);
    show_animal(&d); printf("\n");
    show_animal(&p); printf("\n");

    /* copies into Animal places are Animals */
    Animal plain = d, zoo0 = d, zoo1 = b, herd1 = d;
    plain.kind = zoo0.kind = zoo1.kind = herd1.kind = ANIMAL;
    printf("%s %s %s %s %s\n", speak(&plain), speak(&zoo0), zoo1.name, speak(&herd1), herd1.name);

    Shape *shapes[4] = {make(RECT, 1, 2, 3, 0), make(SQUARE, 2, 2, 2, 0), make(CIRCLE, 3, 0, 0, 1.5), make(SHAPE, 4, 0, 0, 0)};
    double total = 0;
    for (int i = 0; i < 4; i++) {
        printf("#%d %s %.2f\n", shapes[i]->id, kind(shapes[i]), area(shapes[i]));
        total += area(shapes[i]);
    }
    printf("%.2f\n", total);
    Shape sq = {SQUARE, 5, 3, 3, 0};
    show_float(area(&sq) * 2); printf(" %s ", kind(&sq)); show_float(sq.w); printf("\n");
    for (int i = 0; i < 4; i++) destroy(shapes[i]);
    /* sq is cleaned up where main ends: its class's destructor, then its bases' */
    printf("~Rect %d\n~Shape %d\n", sq.id, sq.id);
    return 0;
}
