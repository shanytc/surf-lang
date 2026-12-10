/* Stores of 0 to memory known to be 0 (see known_zero.sf) */
#include <stdio.h>
#include <string.h>

typedef struct {
    unsigned char cells[40];
    int x, y, score, over;
} Box;

static void reset(Box *b) {
    for (int i = 0; i < 40; i++) b->cells[i] = 0;
    b->x = 0; b->y = 0; b->score = 0; b->over = 0;
}
static void fill(Box *b, int v) {
    for (int i = 0; i < 40; i++) b->cells[i] = (unsigned char)(v + i);
    b->score = v * 3;
}
static int sum(const Box *b) {
    int s = 0;
    for (int i = 0; i < 40; i++) s = s * 31 + b->cells[i];
    return s * 7 + b->x * 5 + b->y * 3 + b->score + b->over;
}

int main(void) {
    Box a;
    memset(&a, 0, sizeof a);
    reset(&a);
    printf("%d\n", sum(&a));
    /* a number, then 0 */
    Box b;
    memset(&b, 0, sizeof b);
    b.x = 5;
    b.x = 0;
    b.y = 9;
    reset(&b);
    printf("%d\n", sum(&b));
    /* the address given to a function that writes, then 0s */
    Box c;
    memset(&c, 0, sizeof c);
    fill(&c, 11);
    c.cells[3] = 0;
    c.score = 0;
    printf("%d\n", sum(&c));
    /* a write through a copy of a pointer to it, then 0 */
    Box d;
    memset(&d, 0, sizeof d);
    unsigned char *p = &d.cells[0];
    p[5] = 9;
    p[6] = 8;
    d.cells[5] = 0;
    printf("%d\n", sum(&d));
    /* other numbers in a loop, then a loop of 0s over some of them */
    Box e;
    memset(&e, 0, sizeof e);
    for (int i = 0; i < 40; i++) e.cells[i] = (unsigned char)(i * 7);
    for (int i = 0; i < 20; i++) e.cells[i] = 0;
    printf("%d\n", sum(&e));
    /* cleared, a call that may write it (it knows where it is), then 0s */
    Box f;
    memset(&f, 0, sizeof f);
    Box *q = &f;
    fill(q, 3);
    reset(&f);
    f.over = 0;
    printf("%d %d\n", sum(&f), sum(q));
    return 0;
}
