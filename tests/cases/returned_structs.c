/* Structs a function returns, made where the caller wants them (see returned_structs.sf) */
#include <stdio.h>

typedef struct { int x[40]; int n; int tag; } Path;

/* made in the caller's place: only numbers come in, nothing is called */
static Path line(int from, int count) {
    Path p;
    for (int i = 0; i < count && i < 40; i++) p.x[i] = from + i * 3;
    p.n = count < 40 ? count : 40;
    if (count > 20) {
        p.tag = 2;
        return p;
    }
    p.tag = 1;
    return p;
}

/* given a pointer: the caller's place may be what it points to */
static Path shifted(const Path *q, int by) {
    Path p;
    p.n = q->n;
    for (int i = 0; i < q->n; i++) p.x[i] = q->x[i] + by;
    p.tag = q->tag + 10;
    return p;
}

Path kept;

/* reads a global the result may be put in */
static Path from_kept(int add) {
    Path p;
    p.n = kept.n;
    for (int i = 0; i < kept.n; i++) p.x[i] = kept.x[i] * 2 + add;
    p.tag = kept.tag;
    return p;
}

static int twice(int v) { return v * 2; }
/* calls a function */
static Path doubled(int count) {
    Path p;
    p.n = count;
    for (int i = 0; i < count; i++) p.x[i] = twice(i);
    p.tag = 7;
    return p;
}

static int sum(const Path *p) {
    int s = p->tag * 1000;
    for (int i = 0; i < p->n; i++) s += p->x[i] * (i + 1);
    return s;
}

int main(void) {
    Path a = line(5, 12);
    Path b = line(-3, 30);
    printf("%d %d\n", sum(&a), sum(&b));
    a = line(100, 4);
    printf("%d %d %d\n", sum(&a), a.n, a.x[3]);
    Path c = shifted(&a, 7);
    a = shifted(&a, 1);
    printf("%d %d\n", sum(&c), sum(&a));
    kept = line(2, 9);
    kept = from_kept(1);
    printf("%d\n", sum(&kept));
    Path d = doubled(15);
    printf("%d\n", sum(&d));
    return 0;
}
