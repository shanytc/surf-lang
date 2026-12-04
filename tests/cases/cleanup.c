#include <stdio.h>

/* What Sulfur's automatic cleanup does, written out by hand. */
typedef struct { const char *name; } Tracker;
static Tracker tracker(const char *name) { Tracker t = {name}; printf("+%s\n", name); return t; }
static void untrack(Tracker *t) { printf("-%s\n", t->name); }

typedef struct { int id; Tracker inner; } Holder;
static void unhold(Holder *h) { untrack(&h->inner); }

static void unguard(int level) { printf("-guard %d\n", level); }

static void consume(Tracker t) {
    printf("consume %s\n", t.name);
    untrack(&t);
}

static Tracker make(const char *name) {
    Tracker t = tracker(name);
    Tracker unused = tracker("scratch");
    untrack(&unused);
    return t;
}

static int early(int leave) {
    if (leave == 1) {
        unguard(2);
        unguard(1);
        return 10;
    }
    unguard(1);
    return 20;
}

int main(void) {
    Tracker a = tracker("a");
    {
        Tracker b = tracker("b");
        printf("in the if\n");
        untrack(&b);
    }
    for (int i = 0; i < 3; i++) {
        Tracker round = tracker("round");
        if (i == 1) { untrack(&round); continue; }
        if (i == 2) { untrack(&round); break; }
        printf("round %d\n", i);
        untrack(&round);
    }
    Tracker moved = a;
    consume(moved);
    Tracker made = make("made");
    int e1 = early(1);
    printf("%d\n", e1);
    int e2 = early(2);
    printf("%d\n", e2);
    Tracker temporary = tracker("temporary");
    printf("%s\n", temporary.name);
    untrack(&temporary);
    Holder holder = {1, tracker("inner")};
    /* (Sulfur makes an array's values last to first) */
    Tracker second = tracker("second"), first = tracker("first");
    Tracker again = tracker("again");
    untrack(&made);
    made = again;
    printf("end of main %d\n", holder.id);
    printf("-derived\n-base\n");
    untrack(&first);
    untrack(&second);
    unhold(&holder);
    untrack(&made);
    return 0;
}
