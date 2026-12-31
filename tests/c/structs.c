// Structs, unions, bit fields, enums: how they're laid out, copied, given and given back.
#include <stddef.h>
#include <stdio.h>
#include <string.h>

typedef struct Node Node;
struct Node { int value; Node *next; };
typedef struct { char a; int b; char c; double d; short e; } Gaps;
#pragma pack(push, 1)
typedef struct { char a; int b; char c; double d; short e; } Tight;
#pragma pack(pop)
typedef union { unsigned u; float f; unsigned char b[4]; } Bits;
struct Flags { unsigned low : 3; unsigned mid : 5; int sign : 4; unsigned : 0; unsigned next : 9; };
enum Color { RED, GREEN = 5, BLUE, LAST = BLUE + 10 };
typedef struct { double x, y, z; } Vec;
typedef struct { Vec at; enum Color color; char name[12]; union { int i; double d; }; struct { int deep; } in; } Thing;

static Vec add(Vec a, Vec b) { a.x += b.x; a.y += b.y; a.z += b.z; return a; }
static Vec scaled(const Vec *v, double by) { return (Vec){v->x * by, v->y * by, v->z * by}; }
static struct Flags flags(int n) { struct Flags f = {n, n, n, n}; return f; }
static Thing table[] = {
    {{1, 2, 3}, GREEN, "first", {7}, {8}},
    [2] = {.name = "third", .color = BLUE, .at.y = 5.5, .d = 2.5},
    {.in.deep = 4},
};
static int sum(Node *n) { return n ? n->value + sum(n->next) : 0; }

int main(void) {
    printf("%zu %zu %zu %zu\n", sizeof(Gaps), offsetof(Gaps, d), sizeof(Tight), offsetof(Tight, d));
    printf("%zu %zu %zu\n", sizeof(Bits), sizeof(struct Flags), sizeof(Thing));
    Bits b;
    b.f = 1.0f;
    printf("%08x %d %d\n", b.u, b.b[3], b.b[0]);
    struct Flags f = flags(0x7d);
    printf("%d %d %d %d\n", f.low, f.mid, f.sign, f.next);
    f.low = 9;
    f.sign = 7;
    f.sign++;
    f.mid -= 30;
    f.next |= 0x180;
    printf("%d %d %d %d\n", f.low, f.mid, f.sign, f.next);
    printf("%d %d %d %d\n", RED, GREEN, BLUE, LAST);
    Vec v = add((Vec){1, 2, 3}, scaled(&(Vec){.x = 1, .z = 2}, 10));
    printf("%g %g %g\n", v.x, v.y, v.z);
    Vec w = v, *p = &w;
    p->x = -1;
    (*p).y++;
    printf("%g %g %g %g\n", v.x, w.x, w.y, add(v, w).z);
    printf("%zu\n", sizeof table / sizeof *table);
    for (int i = 0; i < 4; i++) printf("%g %d '%s' %d %d\n", table[i].at.y, table[i].color, table[i].name, table[i].i, table[i].in.deep);
    printf("%g\n", table[2].d);
    Node c = {3, 0}, bb = {2, &c}, a = {1, &bb};
    printf("%d %d\n", sum(&a), a.next->next->value);
    Thing copy = table[0];
    strcpy(copy.name, "copy");
    copy.at = w;
    table[1] = copy;
    printf("%s %s %g\n", table[0].name, table[1].name, table[1].at.y);
    Node nodes[3] = {{1}, {2}, {3}};
    for (int i = 0; i < 2; i++) nodes[i].next = nodes + i + 1;
    printf("%d %td\n", sum(nodes), nodes[1].next - nodes);
    struct { int n; int data[4]; } arrays[2] = {{1, {1, 2}}, {2, {[3] = 9}}}, *q = arrays;
    q++;
    printf("%d %d %d\n", q->n, q->data[3], arrays[0].data[1]);
    Vec chosen = v.x > 5 ? v : w;
    printf("%g\n", chosen.x);
    printf("%d\n", memcmp(&v, &w, sizeof v) != 0);
    return 0;
}
