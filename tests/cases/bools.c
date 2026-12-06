#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>

static const char *truth(int value) { return value ? "true" : "false"; }

typedef struct { bool on; int count; bool done; } Flags;
typedef struct { bool open; int uses; } Door;

static void toggle(Door *door) {
    door->open = !door->open;
    door->uses += 1;
}

static bool is_even(int n) { return n % 2 == 0; }
static bool negate(bool b) { return !b; }
static void set(bool *p) { *p = 7; }
static int count_set(bool *flags, int n) {
    int count = 0;
    for (int i = 0; i < n; i++) count += flags[i];
    return count;
}
static bool any(bool flags[3]) { return flags[0] || flags[1] || flags[2]; }

static bool global_flag = true;
static bool ready;

static void show_flags(Flags f) { printf("Flags { on: %s, count: %d, done: %s }", truth(f.on), f.count, truth(f.done)); }
static void show_bools(const bool *v, int n) {
    printf("[");
    for (int i = 0; i < n; i++) printf("%s%s", i ? ", " : "", truth(v[i]));
    printf("]");
}

int main(void) {
    int x = 5;
    bool big = x > 3;
    printf("%s\n", truth(big));
    printf("%s %s %s %s %s %s %s %s\n", truth(x > 3), truth(x < 3), truth(true), truth(false), truth(!true), truth(!big), truth(true), truth(false));
    printf("%s %s %s %s %s %s %s\n", truth(big && x == 5), truth(big || false), truth(big && !big), truth(1 < x && x <= 5), truth(x && 0), truth(!x), truth(!!x));

    printf("%d %d %d %d %d %d\n", big + 1, true + true, big * 10, -big, big << 3, (x > 1) + (x > 2) + (x > 9));
    int evens = 0;
    for (int i = 0; i < 10; i++) evens += is_even(i);
    printf("%d %d %d %d\n", evens, big ? 10 : 20, (int)big, (int)false);

    printf("%s %s %-6s|%s\n", truth(big), truth(x == 9), truth(big), truth(big));
    printf("%d %d\n", big, x == 9);

    bool b = 5;
    bool c = 0;
    bool d = x;
    bool e = -1;
    printf("%s %s %s %s %s %s %s %s %d\n", truth(b), truth(c), truth(d), truth(e), truth((bool)x), truth((bool)x), truth((bool)0), truth((bool)42), (int)sizeof(bool));
    b = 0;
    c = x - 5;
    d = x * 2;
    printf("%s %s %s %s %s %s %s\n", truth(b), truth(c), truth(d), truth(is_even(4)), truth(is_even(7)), truth(negate(is_even(4))), truth(negate(3)));

    printf("%s %s %s %d %d %s %s\n", truth(big & true), truth(big | false), truth(big ^ true), big & 1, big | 6, truth(big == true), truth(big != false));

    Flags f = {true, 3, false};
    show_flags(f);
    printf(" %s %s %d\n", truth(f.on), truth(f.done), (int)sizeof(Flags));
    f.done = f.count;
    f.on = f.count > 5;
    show_flags(f);
    printf("\n");
    bool flags[3] = {true, false, true};
    bool none[3] = {false, false, false};
    show_bools(flags, 3);
    printf(" %s %s %s %d\n", truth(flags[1]), truth(any(flags)), truth(any(none)), count_set(flags, 3));
    bool marks[4] = {1, 0, 1};
    marks[3] = 9;
    show_bools(marks, 4);
    printf(" %d\n", count_set(marks, 4));
    bool t = false;
    set(&t);
    printf("%s %d\n", truth(t), (int)sizeof(bool[4]));
    Door door = {false, 0};
    toggle(&door);
    toggle(&door);
    toggle(&door);
    printf("Door { open: %s, uses: %d } %s\n", truth(door.open), door.uses, truth(door.open));

    int mixed = false;
    mixed = 5;
    printf("%d %s %s\n", mixed, truth(global_flag), truth(ready));
    ready = x;
    global_flag = !global_flag;
    printf("%s %s\n", truth(ready), truth(global_flag));

    if (big) printf("big\n");
    if (x) printf("x\n");
    while (true) break;
    bool both = (x > 1) == (x > 2);
    printf("%s %s %s %s\n", truth(both), truth(big == 1), truth(big < 2), truth(true > false));
    return 0;
}
