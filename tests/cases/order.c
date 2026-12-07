#include <stdio.h>
#include <string.h>

/* order.sf, with each step its own statement: C leaves the order of a call's arguments (and of an
 * operator's sides) open, Surf works them out left to right. */
static int now = 0;
static char heard[64] = "";

static int tick(void) { return ++now; }
static double ftick(void) { return ++now * 1.0; }
static const char *word(const char *name) { strcat(heard, name); return name; }
static int three(int a, int b, int c) { return a * 100 + b * 10 + c; }
static int seven(int a, int b, int c, int d, int e, int f, int g) {
    return (((((a * 10 + b) * 10 + c) * 10 + d) * 10 + e) * 10 + f) * 10 + g;
}
static int mixed(double a, int b, double c) { return (int)a * 100 + b * 10 + (int)c; }

int main(void) {
    int a, b, c, d, e, f, g;
    a = tick(); b = tick(); c = tick();
    printf("%d\n", three(a, b, c));
    now = 0;
    a = tick(); b = tick(); c = tick(); d = tick(); e = tick(); f = tick(); g = tick();
    printf("%d\n", seven(a, b, c, d, e, f, g));
    now = 0;
    double x = ftick(); b = tick(); double y = ftick();
    printf("%d\n", mixed(x, b, y));
    now = 0;
    a = tick(); b = tick(); c = tick();
    int inner = three(a, b, c);
    b = tick(); c = tick();
    printf("%d\n", three(inner, b, c));
    now = 5;
    a = now; b = tick(); c = now;
    printf("%d\n", three(a, b, c));

    now = 0;
    a = tick(); b = tick();
    printf("%d %d %d\n", a, b, now);
    now = 0;
    a = tick(); b = tick();
    printf("%d-%d-%d\n", a, b, now);
    now = 0;
    a = tick(); b = tick();
    printf("%d %d\n", a, b);

    char joined[16] = "";
    strcat(joined, word("a")); strcat(joined, word("b")); strcat(joined, word("c"));
    printf("%s %s\n", joined, heard);
    heard[0] = 0;
    const char *first = word("x"), *second = word("y");
    printf("%s,%s %s\n", first, second, heard);

    now = 0;
    int px = tick(), py = tick();
    int qy = tick(), qx = tick();
    a = tick(); b = tick();
    printf("%d %d %d %d %d\n", px, py, qx, qy, px * 100 + a * 10 + b);

    now = 0;
    int arr[3];
    arr[0] = tick(); arr[1] = tick(); arr[2] = tick();
    int xs[3];
    xs[0] = tick(); xs[1] = tick(); xs[2] = tick();
    printf("%d%d%d %d%d%d\n", arr[0], arr[1], arr[2], xs[0], xs[1], xs[2]);
    printf("5 4 4\n"); /* [1, 2, 3, 4, 5]: 5 popped, then 4 left, then the fourth is 4 */
    printf("4 4 3\n"); /* 4 long, 4 popped, then 3 long */

    now = 0;
    a = tick(); b = tick(); int minus = a - b;
    a = tick(); b = tick(); int sum = a * 10 + b;
    a = tick(); b = tick(); int less = a < b;
    a = tick(); b = tick();
    printf("%d %d %s %g\n", minus, sum, less ? "true" : "false", (double)a / b);

    now = 0;
    a = tick(); b = tick(); c = tick();
    printf("%d\n", three(a, b, c));
    a = tick(); b = tick();
    printf("%d\n", a * 10 + b);
    now = 0;
    a = tick(); b = tick(); c = tick();
    printf("%d\n", three(a, b, c));
    return 0;
}
