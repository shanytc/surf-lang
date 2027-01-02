/* Functions with the same code are functions of their own: their addresses differ, wherever those are kept (first in a
   table, later in one, in a struct, in a variable, taken where they're compared), and calls of them give the same. */
#include <stdio.h>

typedef int (*fp)(int);

static int one(int x) { return x * 7 + 3; }
static int two(int x) { return x * 7 + 3; }
static int three(int x) { return x * 7 + 3; }
static int four(int x) { return x * 7 + 3; }
static int five(int x) { return x * 7 + 3; }
static int six(int x) { return x * 7 + 3; }

static fp a[] = { one };
static fp b[] = { two, three };
struct kept { int n; fp f; };
static struct kept c = { 1, four };
static fp d = five;

static int same(fp x, fp y) { return x == y; }

int main(void) {
    fp all[6];
    int i, j, alike = 0, sum = 0;
    all[0] = a[0];
    all[1] = b[0];
    all[2] = b[1];
    all[3] = c.f;
    all[4] = d;
    all[5] = six;
    for (i = 0; i < 6; i++) {
        for (j = 0; j < 6; j++) {
            alike += all[i] == all[j];
            sum += all[i](j);
        }
    }
    printf("%d %d\n", alike, sum);
    printf("%d %d %d\n", same(a[0], one), same(a[0], b[0]), same(b[1], three));
    printf("%d %d\n", same(c.f, d), same(six, all[5]));
    return 0;
}
